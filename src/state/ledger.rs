//! Immutable authentication history indexed by product and exact version.
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::{ArtifactIdentity, read_json, schema};
use crate::error::{Error, Result};
use crate::files;
use crate::identity::{ExactVersion, HOSTS, release_directory};

type Identities = BTreeMap<String, ArtifactIdentity>;

#[derive(Clone, Copy)]
pub(crate) enum IdentityKind {
    Release,
    Manager,
}

impl IdentityKind {
    fn directory(self) -> &'static str {
        match self {
            Self::Release => "releases",
            Self::Manager => "managers",
        }
    }

    fn validate(self, version: &ExactVersion, host: &str, record: &ArtifactIdentity) -> Result<()> {
        if !HOSTS.contains(&host) {
            return Err(Error::operational("unsupported identity host"));
        }
        record.validate()?;
        match self {
            Self::Release => record.bind_release(version, host),
            Self::Manager => record.bind_manager(version, host),
        }
    }

    fn republication(self) -> Error {
        match self {
            Self::Release => {
                Error::operational("release republication differs from the remembered identity")
            }
            Self::Manager => {
                Error::operational("manager republication differs from the remembered identity")
            }
        }
    }

    fn manifest_republication(self) -> Error {
        match self {
            Self::Release => Error::operational(
                "release manifest republication differs from a remembered identity for another host",
            ),
            Self::Manager => self.republication(),
        }
    }
}

#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct LegacyLedger {
    schema: u32,
    releases: Identities,
    #[serde(default)]
    managers: Identities,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct VersionRecord {
    schema: u32,
    version: String,
    hosts: Identities,
}

pub(crate) struct Ledger<'a> {
    home: &'a Path,
    legacy: LegacyLedger,
}

impl<'a> Ledger<'a> {
    pub(super) fn open(home: &'a Path) -> Result<Self> {
        let path = home.join("identities.json");
        let legacy = if let Some(legacy) = read_json::<LegacyLedger>(&path)? {
            schema(legacy.schema, &path)?;
            for (kind, entries) in [
                (IdentityKind::Release, &legacy.releases),
                (IdentityKind::Manager, &legacy.managers),
            ] {
                for (name, entry) in entries {
                    let (version, host) =
                        release_directory(name).map_err(|error| Error::file(&path, error))?;
                    kind.validate(&version, host, entry)
                        .map_err(|error| Error::file(&path, error))?;
                }
            }
            legacy
        } else {
            LegacyLedger::default()
        };
        Ok(Self { home, legacy })
    }

    fn directory(&self, kind: IdentityKind, version: &ExactVersion) -> PathBuf {
        // Hash the canonical version to preserve case-sensitive SemVer identities
        // on case-insensitive filesystems and keep directory names short.
        let key = crate::distribution::hex(&Sha256::digest(version.to_string()));
        self.home
            .join("identities")
            .join(kind.directory())
            .join(key)
    }

    fn records(&self, kind: IdentityKind, version: &ExactVersion) -> Result<Identities> {
        let directory = self.directory(kind, version);
        let mut hosts = Identities::new();
        // Check every new directory component before opening the bounded record.
        let mut present = true;
        for component in directory
            .ancestors()
            .take(3)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
        {
            match fs::symlink_metadata(component) {
                Ok(_) => files::managed_directory(component)?,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    present = false;
                    break;
                }
                Err(error) => return Err(Error::file(component, error)),
            }
        }
        if present {
            let path = directory.join("record.json");
            if let Some(record) = read_json::<VersionRecord>(&path)? {
                schema(record.schema, &path)?;
                if record.version != version.to_string() || record.hosts.is_empty() {
                    return Err(Error::file(
                        &path,
                        "invalid identity record version or host inventory",
                    ));
                }
                for (host, entry) in &record.hosts {
                    kind.validate(version, host, entry)
                        .map_err(|error| Error::file(&path, error))?;
                }
                hosts = record.hosts;
            }
        }
        let legacy = match kind {
            IdentityKind::Release => &self.legacy.releases,
            IdentityKind::Manager => &self.legacy.managers,
        };
        for host in HOSTS {
            if let Some(entry) = legacy.get(&format!("{version}-{host}")) {
                if hosts.get(host).is_some_and(|known| known != entry) {
                    return Err(kind.republication());
                }
                hosts.insert(host.to_owned(), entry.clone());
            }
        }
        if let Some(first) = hosts.values().next() {
            if hosts
                .values()
                .any(|entry| entry.manifest_sha256 != first.manifest_sha256)
            {
                return Err(kind.manifest_republication());
            }
        }
        Ok(hosts)
    }

    pub(crate) fn get(
        &self,
        kind: IdentityKind,
        version: &ExactVersion,
        host: &str,
    ) -> Result<Option<ArtifactIdentity>> {
        Ok(self.records(kind, version)?.remove(host))
    }

    fn checked(
        &self,
        kind: IdentityKind,
        version: &ExactVersion,
        host: &str,
        identity: &ArtifactIdentity,
    ) -> Result<Identities> {
        kind.validate(version, host, identity)?;
        let hosts = self.records(kind, version)?;
        if hosts.get(host).is_some_and(|old| old != identity) {
            return Err(kind.republication());
        }
        if hosts
            .values()
            .any(|old| old.manifest_sha256 != identity.manifest_sha256)
        {
            return Err(kind.manifest_republication());
        }
        Ok(hosts)
    }

    pub(crate) fn check(
        &self,
        kind: IdentityKind,
        version: &ExactVersion,
        host: &str,
        identity: &ArtifactIdentity,
    ) -> Result<()> {
        self.checked(kind, version, host, identity).map(|_| ())
    }

    // Caller holds the home mutation lock. A repeated identity needs no write.
    pub(crate) fn remember(
        &self,
        kind: IdentityKind,
        version: &ExactVersion,
        host: &str,
        identity: &ArtifactIdentity,
    ) -> Result<()> {
        let mut hosts = self.checked(kind, version, host, identity)?;
        if hosts.contains_key(host) {
            return Ok(());
        }
        hosts.insert(host.to_owned(), identity.clone());
        let record = VersionRecord {
            schema: 1,
            version: version.to_string(),
            hosts,
        };
        let mut bytes = serde_json::to_vec_pretty(&record)
            .map_err(|error| Error::operational(error.to_string()))?;
        bytes.push(b'\n');
        if bytes.len() > 1024 * 1024 {
            return Err(Error::operational(
                "identity record exceeds the 1 MiB limit",
            ));
        }
        let directory = self.directory(kind, version);
        for component in directory
            .ancestors()
            .take(3)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
        {
            files::create_directory(component)?;
        }
        files::replace(&directory, "record.json", &bytes, 0o600)
    }
}

#[cfg(test)]
impl Ledger<'_> {
    pub(super) fn snapshot(&self, kind: IdentityKind) -> Result<Identities> {
        let mut result = match kind {
            IdentityKind::Release => self.legacy.releases.clone(),
            IdentityKind::Manager => self.legacy.managers.clone(),
        };
        let parent = self.home.join("identities").join(kind.directory());
        let entries = match fs::read_dir(&parent) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(result),
            Err(error) => return Err(Error::file(&parent, error)),
        };
        for entry in entries {
            let path = entry.map_err(|error| Error::file(&parent, error))?.path();
            if let Some(record) = read_json::<VersionRecord>(&path.join("record.json"))? {
                let version = ExactVersion::parse(&record.version)?;
                for (host, identity) in self.records(kind, &version)? {
                    result.insert(format!("{version}-{host}"), identity);
                }
            }
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn identity(kind: IdentityKind, version: &ExactVersion, host: &str) -> ArtifactIdentity {
        let (manifest_target, artifact_target) = match kind {
            IdentityKind::Release => (
                format!("releases/{version}/manifest.json"),
                format!("releases/{version}/{host}.tar.zst"),
            ),
            IdentityKind::Manager => (
                format!("qleisliup/{version}/manifest.json"),
                format!("qleisliup/{version}/{host}/qleisliup"),
            ),
        };
        ArtifactIdentity {
            manifest_target,
            artifact_target,
            manifest_sha256: "a".repeat(64),
            artifact_sha256: "b".repeat(64),
            artifact_size: 42,
        }
    }

    #[test]
    fn history_grows_past_the_legacy_limit_and_retains_manifest_bindings() {
        const LIMIT: usize = 1024 * 1024;
        let temp = tempfile::tempdir().unwrap();
        let home = crate::state::Home {
            path: temp.path().to_owned(),
        };
        let _lock = home.lock().unwrap();
        let (host, other) = (HOSTS[0], HOSTS[1]);
        let old_version = ExactVersion::parse("1.0.0").unwrap();
        let kind = IdentityKind::Release;
        let old = identity(kind, &old_version, host);
        let mut legacy = LegacyLedger {
            schema: 1,
            ..LegacyLedger::default()
        };
        for patch in 0..4000 {
            let version = ExactVersion::parse(&format!("1.0.{patch}")).unwrap();
            legacy
                .releases
                .insert(format!("{version}-{host}"), identity(kind, &version, host));
        }
        let mut bytes = serde_json::to_vec_pretty(&legacy).unwrap();
        while bytes.len() > LIMIT {
            for _ in 0..((bytes.len() - LIMIT) / 400).max(1) {
                legacy.releases.pop_last().unwrap();
            }
            bytes = serde_json::to_vec_pretty(&legacy).unwrap();
        }
        assert!(bytes.len() > LIMIT - 1024);
        let legacy_path = home.path.join("identities.json");
        fs::write(&legacy_path, &bytes).unwrap();
        let ledger = home.ledger().unwrap();
        let mut aggregate = bytes.len();
        for (kind, version) in [
            (IdentityKind::Release, "2.0.0"),
            (IdentityKind::Release, "2.0.0+Build"),
            (IdentityKind::Release, "2.0.0+build"),
            (IdentityKind::Manager, "2.0.0"),
        ] {
            let version = ExactVersion::parse(version).unwrap();
            let record = identity(kind, &version, host);
            ledger.remember(kind, &version, host, &record).unwrap();
            assert_eq!(
                home.ledger().unwrap().get(kind, &version, host).unwrap(),
                Some(record)
            );
            aggregate += fs::metadata(ledger.directory(kind, &version).join("record.json"))
                .unwrap()
                .len() as usize;
            let mut conflicting = identity(kind, &version, other);
            conflicting.manifest_sha256 = "c".repeat(64);
            assert!(
                ledger
                    .remember(kind, &version, other, &conflicting)
                    .is_err()
            );
            ledger
                .remember(kind, &version, other, &identity(kind, &version, other))
                .unwrap();
        }
        assert!(aggregate > LIMIT);
        assert_eq!(fs::read(legacy_path).unwrap(), bytes);
        assert_eq!(ledger.get(kind, &old_version, host).unwrap(), Some(old));
        let mut conflicting = identity(kind, &old_version, other);
        conflicting.manifest_sha256 = "c".repeat(64);
        assert!(
            ledger
                .remember(kind, &old_version, other, &conflicting)
                .is_err()
        );
    }

    #[test]
    fn addressed_shards_reject_invalid_bindings_without_affecting_other_versions() {
        let temp = tempfile::tempdir().unwrap();
        let ledger = Ledger::open(temp.path()).unwrap();
        let version = ExactVersion::parse("2.0.0").unwrap();
        let other = ExactVersion::parse("2.0.1").unwrap();
        let kind = IdentityKind::Manager;
        let host = HOSTS[0];
        ledger
            .remember(kind, &version, host, &identity(kind, &version, host))
            .unwrap();
        let directory = ledger.directory(kind, &version);
        let path = directory.join("record.json");
        let mut record: VersionRecord = read_json(&path).unwrap().unwrap();
        record.version = other.to_string();
        fs::write(&path, serde_json::to_vec(&record).unwrap()).unwrap();
        assert!(ledger.get(kind, &version, host).is_err());
        assert!(ledger.get(kind, &other, host).unwrap().is_none());
    }

    // The owner can damage a record. A damaged record must fail closed or still
    // bind every surviving entry to the version and host it is stored under.
    #[test]
    fn mutated_version_records_fail_closed_or_stay_bound_to_their_version_and_host() {
        let temp = tempfile::tempdir().unwrap();
        let home = crate::state::Home {
            path: temp.path().to_owned(),
        };
        let _lock = home.lock().unwrap();
        let ledger = home.ledger().unwrap();
        let version = ExactVersion::parse("0.4.0").unwrap();
        let mut generator = crate::mutation::Mutator::new(0x5eed_1ed6);
        for kind in [IdentityKind::Release, IdentityKind::Manager] {
            for host in &HOSTS[..2] {
                ledger
                    .remember(kind, &version, host, &identity(kind, &version, host))
                    .unwrap();
            }
            let path = ledger.directory(kind, &version).join("record.json");
            let original = fs::read(&path).unwrap();
            let (mut accepted, mut rejected) = (0, 0);
            for _ in 0..3_000 {
                fs::write(&path, generator.mutated(&original, 3)).unwrap();
                for host in HOSTS {
                    match ledger.get(kind, &version, host) {
                        Ok(Some(found)) => {
                            accepted += 1;
                            kind.validate(&version, host, &found).unwrap();
                        }
                        Ok(None) => accepted += 1,
                        Err(_) => rejected += 1,
                    }
                }
                // A record stored under one version never answers for another.
                let other = ExactVersion::parse("0.4.1").unwrap();
                assert!(matches!(ledger.get(kind, &other, HOSTS[0]), Ok(None)));
            }
            assert!(accepted > 0 && rejected > 0, "{accepted} {rejected}");
            fs::write(&path, &original).unwrap();
            for host in &HOSTS[..2] {
                assert_eq!(
                    ledger.get(kind, &version, host).unwrap(),
                    Some(identity(kind, &version, host))
                );
            }
        }
    }
}
