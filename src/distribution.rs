//! TUF is the only authority for downloaded distribution bytes.
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU64, Ordering},
};
use std::time::Duration;

use async_trait::async_trait;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tempfile::TempDir;
use tough::{
    Repository, RepositoryLoader, TargetName, Transport, TransportError, TransportErrorKind,
    TransportStream,
};
use url::Url;

use crate::error::{Error, Result};
use crate::{files, state::Home};

pub(crate) const SMALL_TARGET: u64 = 1024 * 1024;
pub(crate) const ARCHIVE_TARGET: u64 = 512 * 1024 * 1024;
// tough 0.24.0 reads only these persistent records on the next refresh.
// Delegated role versions remain protected by the signed snapshot; their bytes
// are re-fetched and verified, so versioned delegated cache files need not grow
// across refreshes. Validate the complete working store before compacting it.
const PERSISTENT_ROLES: [&str; 5] = [
    "root.json",
    "timestamp.json",
    "snapshot.json",
    "targets.json",
    "latest_known_time.json",
];

pub(crate) struct Source<T> {
    pub(crate) root: Vec<u8>,
    pub(crate) metadata: Url,
    pub(crate) targets: Url,
    pub(crate) transport: T,
    pub(crate) deadlines: Deadlines,
}

// The byte and request budgets bound how much a server can make the client
// read. These bound how long it can take, so a stalled or trickling server
// cannot hold the home mutation lock indefinitely.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Deadlines {
    /// The whole metadata refresh.
    pub(crate) refresh: Duration,
    /// One target read, before the allowance for its signed length.
    pub(crate) target: Duration,
    /// The slowest average target rate allowed, in bytes per second.
    pub(crate) rate: u64,
}

impl Default for Deadlines {
    fn default() -> Self {
        Self {
            refresh: Duration::from_secs(120),
            target: Duration::from_secs(60),
            rate: 32 * 1024,
        }
    }
}

impl Deadlines {
    fn for_target(&self, size: u64) -> Duration {
        self.target
            .saturating_add(Duration::from_secs(size / self.rate.max(1)))
    }
}

fn seconds(duration: Duration) -> String {
    let whole = duration.as_secs();
    if duration.subsec_nanos() == 0 {
        format!("{whole}-second")
    } else {
        format!("{:.3}-second", duration.as_secs_f64())
    }
}

impl Source<tough::DefaultTransport> {
    pub(crate) fn official() -> Result<Self> {
        Err(Error::operational(
            "production distribution is not configured: metadata/target URLs and an initial trusted TUF root must be established separately",
        ))
    }
}

// Bound metadata even when a signed snapshot supplies a larger length than
// tough's configured fallback limit. Clones share the refresh-wide budget.
#[derive(Clone, Debug)]
struct Bounded<T> {
    inner: T,
    metadata_phase: Arc<AtomicBool>,
    bytes: Arc<AtomicU64>,
    requests: Arc<AtomicU64>,
}

#[async_trait]
impl<T: Transport + Clone + 'static> Transport for Bounded<T> {
    async fn fetch(&self, url: Url) -> std::result::Result<TransportStream, TransportError> {
        if self.requests.fetch_add(1, Ordering::Relaxed) >= 2048 {
            return Err(TransportError::new_with_cause(
                TransportErrorKind::Other,
                url,
                "refresh request limit exceeded",
            ));
        }
        // tough 0.24.0 eagerly loads metadata before returning Repository; all
        // subsequent Client reads are targets. Classify by that boundary rather
        // than URL prefixes, which can legally overlap or be identical.
        let metadata = self.metadata_phase.load(Ordering::Acquire);
        let stream = self.inner.fetch(url.clone()).await?;
        if !metadata {
            return Ok(stream);
        }
        let budget = self.bytes.clone();
        let mut length = 0_u64;
        Ok(Box::pin(stream.map(move |item| {
            let bytes = item?;
            length = length.saturating_add(bytes.len() as u64);
            let total = budget.fetch_add(bytes.len() as u64, Ordering::Relaxed);
            if length > SMALL_TARGET || total.saturating_add(bytes.len() as u64) > 64 * SMALL_TARGET
            {
                Err(TransportError::new_with_cause(
                    TransportErrorKind::Other,
                    &url,
                    "TUF metadata byte limit exceeded",
                ))
            } else {
                Ok(bytes)
            }
        })))
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Current {
    schema: u32,
    generation: String,
}

pub(crate) fn current_generation(state: &Path) -> Result<Option<String>> {
    let pointer = state.join("current.json");
    let Some(bytes) = files::read_optional(&pointer)? else {
        return Ok(None);
    };
    let current: Current = serde_json::from_slice(&bytes).map_err(|e| Error::file(&pointer, e))?;
    crate::state::schema(current.schema, &pointer)?;
    if !files::generated_name(current.generation.as_bytes(), b"state-") {
        return Err(Error::file(&pointer, "invalid metadata generation"));
    }
    Ok(Some(current.generation))
}

pub(crate) struct Client {
    repository: Repository,
    work: TempDir,
    state: PathBuf,
    deadlines: Deadlines,
}

impl Client {
    // Call only while holding the home mutation lock. tough writes its datastore
    // directly; keep that mutable working copy private and commit immutable
    // snapshots through a durable pointer, including authenticated advances on
    // failed refreshes. A process killed inside tough cannot corrupt old state.
    pub(crate) async fn load<T: Transport + Clone + 'static>(
        home: &Home,
        source: Source<T>,
    ) -> Result<Self> {
        let metadata = home.path.join("metadata");
        files::create_directory(&metadata)?;
        let state = metadata.join("official");
        files::create_directory(&state)?;
        files::create_directory(&state.join("generations"))?;
        let work = files::temporary_directory(&state, "work-")?;
        if let Some(generation) = current_generation(&state)? {
            copy_store(&state.join("generations").join(generation), work.path())?;
        } else {
            if source.root.len() as u64 > SMALL_TARGET {
                return Err(Error::operational("trusted root exceeds metadata limit"));
            }
            fs::write(work.path().join("root.json"), &source.root)
                .map_err(|e| Error::file(work.path(), e))?;
        }
        let root = files::read_optional(&work.path().join("root.json"))?
            .ok_or_else(|| Error::operational("persisted trusted root is missing"))?;
        let metadata_phase = Arc::new(AtomicBool::new(true));
        let transport = Bounded {
            inner: source.transport,
            metadata_phase: metadata_phase.clone(),
            bytes: Arc::default(),
            requests: Arc::default(),
        };
        let loading = RepositoryLoader::new(&root, source.metadata, source.targets)
            .datastore(work.path())
            .transport(transport)
            .limits(tough::Limits {
                max_root_size: SMALL_TARGET,
                max_timestamp_size: SMALL_TARGET,
                max_snapshot_size: SMALL_TARGET,
                max_targets_size: SMALL_TARGET,
                max_root_updates: 1024,
            })
            .expiration_enforcement(tough::ExpirationEnforcement::Safe)
            .load();
        let deadlines = source.deadlines;
        // tough writes its datastore without atomic replacement, and a write it
        // already handed to a blocking thread outlives the cancelled refresh.
        // Publish nothing from an expired refresh: the last committed
        // generation stays current and the private working copy is discarded.
        let Ok(loaded) = tokio::time::timeout(deadlines.refresh, loading).await else {
            return Err(Error::operational(format!(
                "TUF refresh exceeded its {} deadline; no metadata from it was accepted",
                seconds(deadlines.refresh)
            )));
        };
        metadata_phase.store(false, Ordering::Release);
        checkpoint(&state, work.path())?;
        let repository =
            loaded.map_err(|e| Error::operational(format!("TUF refresh rejected: {e}")))?;
        Ok(Self {
            repository,
            work,
            state,
            deadlines,
        })
    }

    pub(crate) fn info(&self, name: &str, limit: u64) -> Result<TargetInfo> {
        crate::state::relative_path(name)?;
        let target_name = TargetName::new(name).map_err(tuf_error)?;
        let target = self
            .repository
            .targets()
            .signed
            .find_target(&target_name, false)
            .map_err(tuf_error)?;
        if target.length == 0 || target.length > limit {
            return Err(Error::operational(format!(
                "target {name:?} has an invalid or oversized length"
            )));
        }
        Ok(TargetInfo {
            name: name.to_owned(),
            sha256: hex(target.hashes.sha256.as_ref()),
            size: target.length,
        })
    }

    pub(crate) async fn download(&self, info: &TargetInfo, destination: &Path) -> Result<()> {
        let deadline = self.deadlines.for_target(info.size);
        // As in `load`, an expired read publishes nothing from the working copy.
        let Ok(result) =
            tokio::time::timeout(deadline, self.download_inner(info, destination)).await
        else {
            return Err(Error::operational(format!(
                "target {:?} exceeded its {} download deadline",
                info.name,
                seconds(deadline)
            )));
        };
        // Preserve tough's last-observed time without mutating a committed generation.
        checkpoint(&self.state, self.work.path())?;
        result
    }

    async fn download_inner(&self, info: &TargetInfo, destination: &Path) -> Result<()> {
        let name = TargetName::new(&info.name).map_err(tuf_error)?;
        let stream = self
            .repository
            .read_target(&name)
            .await
            .map_err(tuf_error)?
            .ok_or_else(|| Error::operational("authenticated target is absent"))?;
        let mut stream = std::pin::pin!(stream);
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options
            .open(destination)
            .map_err(|e| Error::file(destination, e))?;
        let mut digest = Sha256::new();
        let mut size = 0_u64;
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(tuf_error)?;
            size = size
                .checked_add(chunk.len() as u64)
                .ok_or_else(|| Error::operational("target length overflow"))?;
            if size > info.size {
                return Err(Error::operational("target exceeds authenticated length"));
            }
            digest.update(&chunk);
            file.write_all(&chunk)
                .map_err(|e| Error::file(destination, e))?;
        }
        if size != info.size || hex(&digest.finalize()) != info.sha256 {
            return Err(Error::operational("target digest/length mismatch"));
        }
        file.sync_all().map_err(|e| Error::file(destination, e))
    }
}

pub(crate) struct TargetInfo {
    pub(crate) name: String,
    pub(crate) sha256: String,
    pub(crate) size: u64,
}
pub(crate) fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    bytes
        .iter()
        .flat_map(|b| [DIGITS[(b >> 4) as usize], DIGITS[(b & 15) as usize]])
        .map(char::from)
        .collect()
}
fn tuf_error(error: impl std::fmt::Display) -> Error {
    Error::operational(format!("TUF target rejected: {error}"))
}

fn copy_store(source: &Path, destination: &Path) -> Result<()> {
    files::managed_directory(source)?;
    let mut count = 0;
    let mut total = 0_u64;
    for entry in fs::read_dir(source).map_err(|e| Error::file(source, e))? {
        let entry = entry.map_err(|e| Error::file(source, e))?;
        count += 1;
        if count > 2048 {
            return Err(Error::file(source, "metadata file count limit exceeded"));
        }
        let bytes = files::read_optional(&entry.path())?
            .ok_or_else(|| Error::file(&entry.path(), "metadata disappeared"))?;
        total += bytes.len() as u64;
        if total > 64 * SMALL_TARGET {
            return Err(Error::file(
                source,
                "persisted metadata byte limit exceeded",
            ));
        }
        validate_cached(&entry.path(), &bytes)?;
        if !entry
            .file_name()
            .to_str()
            .is_some_and(|name| PERSISTENT_ROLES.contains(&name))
        {
            continue;
        }
        let path = destination.join(entry.file_name());
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&path).map_err(|e| Error::file(&path, e))?;
        file.write_all(&bytes)
            .and_then(|()| file.sync_all())
            .map_err(|e| Error::file(&path, e))?;
    }
    files::sync_directory(destination)
}

fn checkpoint(state: &Path, work: &Path) -> Result<()> {
    let generations = state.join("generations");
    let snapshot = files::temporary_directory(&generations, "state-")?;
    copy_store(work, snapshot.path())?;
    let generation = snapshot
        .path()
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| Error::operational("invalid generated metadata name"))?
        .to_owned();
    let _kept = snapshot.keep();
    files::sync_directory(&generations)?;
    let bytes = serde_json::to_vec(&Current {
        schema: 1,
        generation,
    })
    .map_err(|e| Error::operational(e.to_string()))?;
    files::replace(state, "current.json", &bytes, 0o600)?;
    crate::cleanup::metadata_generations(state).map_err(|error| {
        Error::operational(format!(
            "metadata checkpoint published; stale cleanup failed: {error}"
        ))
    })
}

fn validate_cached(path: &Path, bytes: &[u8]) -> Result<()> {
    use tough::schema::{Root, Signed, Snapshot, Targets, Timestamp};
    // tough intentionally ignores malformed optional cached JSON. Do not let a
    // corrupt persisted record silently reset a rollback or clock high-water mark.
    let result = match path.file_name().and_then(|n| n.to_str()) {
        Some("root.json") => serde_json::from_slice::<Signed<Root>>(bytes).map(|_| ()),
        Some("timestamp.json") => serde_json::from_slice::<Signed<Timestamp>>(bytes).map(|_| ()),
        Some("snapshot.json") => serde_json::from_slice::<Signed<Snapshot>>(bytes).map(|_| ()),
        Some("latest_known_time.json") => {
            serde_json::from_slice::<jiff::Timestamp>(bytes).map(|_| ())
        }
        Some(name) if name.ends_with(".json") => {
            serde_json::from_slice::<Signed<Targets>>(bytes).map(|_| ())
        }
        _ => return Err(Error::file(path, "unexpected metadata datastore entry")),
    };
    result.map_err(|e| Error::file(path, format!("corrupt persisted TUF metadata: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Answers every request with `chunks` blocks of `size` bytes.
    #[derive(Clone, Debug)]
    struct Blocks {
        size: usize,
        chunks: usize,
    }

    #[async_trait]
    impl Transport for Blocks {
        async fn fetch(&self, _: Url) -> std::result::Result<TransportStream, TransportError> {
            let size = self.size;
            Ok(Box::pin(
                futures_util::stream::iter(0..self.chunks)
                    .map(move |_| Ok(vec![0_u8; size].into())),
            ))
        }
    }

    fn bounded(size: usize, chunks: usize, metadata: bool) -> Bounded<Blocks> {
        Bounded {
            inner: Blocks { size, chunks },
            metadata_phase: Arc::new(AtomicBool::new(metadata)),
            bytes: Arc::default(),
            requests: Arc::default(),
        }
    }

    /// The bytes delivered by one request, or its first error.
    fn fetched(transport: &Bounded<Blocks>) -> std::result::Result<u64, String> {
        tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap()
            .block_on(async {
                let url = Url::parse("https://distribution.invalid/metadata").unwrap();
                let mut stream = transport
                    .fetch(url)
                    .await
                    .map_err(|error| format!("{error:?}"))?;
                let mut total = 0;
                while let Some(chunk) = stream.next().await {
                    total += chunk.map_err(|error| format!("{error:?}"))?.len() as u64;
                }
                Ok(total)
            })
    }

    const MIB: usize = SMALL_TARGET as usize;

    #[test]
    fn deadlines_match_the_specification_and_scale_with_the_signed_length() {
        let deadlines = Deadlines::default();
        assert_eq!(deadlines.refresh, Duration::from_secs(120));
        assert_eq!(deadlines.for_target(0), Duration::from_secs(60));
        assert_eq!(deadlines.for_target(32 * 1024 - 1), Duration::from_secs(60));
        assert_eq!(deadlines.for_target(SMALL_TARGET), Duration::from_secs(92));
        assert_eq!(
            deadlines.for_target(ARCHIVE_TARGET),
            Duration::from_secs(60 + 16_384)
        );
        // Neither a zero rate nor an extreme length divides by zero or overflows.
        let extreme = Deadlines {
            rate: 0,
            ..deadlines
        };
        assert_eq!(extreme.for_target(u64::MAX), Duration::MAX);
        assert_eq!(seconds(Duration::from_secs(120)), "120-second");
        assert_eq!(seconds(Duration::from_millis(300)), "0.300-second");
    }

    #[test]
    fn one_metadata_response_is_bounded_whatever_its_chunking() {
        assert_eq!(fetched(&bounded(MIB, 1, true)), Ok(SMALL_TARGET));
        assert_eq!(fetched(&bounded(MIB / 4, 4, true)), Ok(SMALL_TARGET));
        for (size, chunks) in [(MIB + 1, 1), (MIB / 4, 5), (1, MIB + 1)] {
            let error = fetched(&bounded(size, chunks, true)).unwrap_err();
            assert!(error.contains("metadata byte limit exceeded"), "{error}");
        }
    }

    #[test]
    fn a_refresh_is_bounded_in_total_metadata_bytes_across_clones() {
        let transport = bounded(MIB, 1, true);
        for _ in 0..64 {
            // tough clones its transport; the budget must not reset.
            assert_eq!(fetched(&transport.clone()), Ok(SMALL_TARGET));
        }
        let error = fetched(&transport.clone()).unwrap_err();
        assert!(error.contains("metadata byte limit exceeded"), "{error}");
    }

    #[test]
    fn a_refresh_is_bounded_in_requests_including_target_reads() {
        let transport = bounded(1, 1, true);
        for request in 0..2048 {
            if request == 1024 {
                transport.metadata_phase.store(false, Ordering::Release);
            }
            assert_eq!(fetched(&transport.clone()), Ok(1));
        }
        let error = fetched(&transport).unwrap_err();
        assert!(error.contains("request limit exceeded"), "{error}");
    }

    #[test]
    fn target_reads_leave_the_metadata_byte_bounds() {
        // Target lengths are bounded by their own authenticated metadata.
        let transport = bounded(MIB, 3, false);
        assert_eq!(fetched(&transport), Ok(3 * SMALL_TARGET));
    }

    const ROLE: &[u8] = br#"{"signed":{"_type":"targets","spec_version":"1.0.0","version":1,"expires":"2100-01-01T00:00:00Z","targets":{}},"signatures":[]}"#;

    #[test]
    fn a_persisted_store_is_bounded_in_file_count() {
        let temporary = tempfile::tempdir().unwrap();
        let source = temporary.path().join("source");
        files::create_directory(&source).unwrap();
        for index in 0..2048 {
            fs::write(source.join(format!("{index}.role.json")), ROLE).unwrap();
        }
        let accepted = temporary.path().join("accepted");
        files::create_directory(&accepted).unwrap();
        copy_store(&source, &accepted).unwrap();
        // Superseded delegated files are validated, then left behind.
        assert_eq!(fs::read_dir(&accepted).unwrap().count(), 0);
        fs::write(source.join("2048.role.json"), ROLE).unwrap();
        let rejected = temporary.path().join("rejected");
        files::create_directory(&rejected).unwrap();
        let error = copy_store(&source, &rejected).unwrap_err().to_string();
        assert!(error.contains("file count limit exceeded"), "{error}");
    }

    #[test]
    fn a_persisted_store_is_bounded_in_bytes_and_rejects_foreign_entries() {
        let temporary = tempfile::tempdir().unwrap();
        let source = temporary.path().join("source");
        files::create_directory(&source).unwrap();
        // Trailing whitespace keeps each record valid at exactly 1 MiB.
        let mut padded = ROLE.to_vec();
        padded.resize(MIB, b' ');
        for index in 0..64 {
            fs::write(source.join(format!("{index}.role.json")), &padded).unwrap();
        }
        let destination = |name: &str| {
            let path = temporary.path().join(name);
            files::create_directory(&path).unwrap();
            path
        };
        copy_store(&source, &destination("accepted")).unwrap();
        fs::write(source.join("64.role.json"), ROLE).unwrap();
        let error = copy_store(&source, &destination("oversized"))
            .unwrap_err()
            .to_string();
        assert!(error.contains("byte limit exceeded"), "{error}");
        fs::remove_file(source.join("64.role.json")).unwrap();

        for (name, bytes) in [
            ("notes.txt", ROLE),
            ("1.role.json", b"{}".as_slice()),
            ("root.json", ROLE),
        ] {
            let stray = source.join(name);
            let previous = fs::read(&stray).ok();
            fs::write(&stray, bytes).unwrap();
            assert!(
                copy_store(&source, &destination(&format!("stray-{name}"))).is_err(),
                "accepted {name}"
            );
            match previous {
                Some(previous) => fs::write(&stray, previous).unwrap(),
                None => fs::remove_file(&stray).unwrap(),
            }
        }
    }
}
