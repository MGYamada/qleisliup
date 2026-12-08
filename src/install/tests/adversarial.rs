//! Adversarial archives, metadata, and transports. These cases add no product
//! behavior: they pin down rejections that the specification already requires.
use super::*;
use crate::mutation::Mutator;
use std::os::unix::fs::{MetadataExt, PermissionsExt};

const ROOT: &str = "0.4.0-aarch64-apple-darwin";

fn rooted(path: &str) -> Vec<u8> {
    format!("{ROOT}/{path}").into_bytes()
}

/// A raw ustar header. Unlike `tar::Builder`, nothing validates the name.
fn header(name: &[u8], kind: u8, mode: u32, size: u64) -> tar::Header {
    assert!(name.len() <= 100, "use set_path for split names");
    let mut header = tar::Header::new_ustar();
    header.as_mut_bytes()[..name.len()].copy_from_slice(name);
    header.set_mode(mode);
    header.set_size(size);
    header.as_mut_bytes()[156] = kind;
    header.set_cksum();
    header
}

fn pack(header: &tar::Header, data: &[u8]) -> Vec<u8> {
    let mut bytes = header.as_bytes().to_vec();
    bytes.extend_from_slice(data);
    bytes.resize(bytes.len().div_ceil(512) * 512, 0);
    bytes
}

fn entry(name: &[u8], kind: u8, mode: u32, data: &[u8]) -> Vec<u8> {
    pack(&header(name, kind, mode, data.len() as u64), data)
}

fn file(path: &str) -> Vec<u8> {
    entry(&rooted(path), b'0', 0o644, b"data")
}

fn directory(path: &str) -> Vec<u8> {
    entry(&rooted(path), b'5', 0o755, b"")
}

/// Append the tar end marker and compress.
fn sealed(blocks: &[Vec<u8>]) -> Vec<u8> {
    let mut tar = blocks.concat();
    tar.extend_from_slice(&[0; 1024]);
    zstd::stream::encode_all(tar.as_slice(), 1).unwrap()
}

/// Extract beside a sentinel. Whatever the outcome, nothing may appear outside
/// the release root, and no link, special file, or unsafe mode may exist.
fn confined(archive: &[u8]) -> Result<()> {
    let temporary = tempfile::tempdir().unwrap();
    let base = temporary.path();
    write(&base.join("sentinel/keep"), b"untouched");
    write(&base.join("archive"), archive);
    let payload = base.join("payload");
    fs::create_dir(&payload).unwrap();
    let result = archive::extract(
        &base.join("archive"),
        &payload,
        ROOT,
        archive::Limits::default(),
    );
    let mut names: Vec<_> = fs::read_dir(base)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    names.sort();
    assert_eq!(names, ["archive", "payload", "sentinel"]);
    assert_eq!(fs::read(base.join("sentinel/keep")).unwrap(), b"untouched");
    assert_eq!(fs::read_dir(base.join("sentinel")).unwrap().count(), 1);
    for entry in fs::read_dir(&payload).unwrap() {
        assert_eq!(entry.unwrap().file_name(), ROOT);
    }
    audit(&payload, result.is_ok());
    result.map(|root| assert_eq!(root, payload.join(ROOT)))
}

fn audit(directory: &Path, published: bool) {
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        let metadata = fs::symlink_metadata(&path).unwrap();
        let mode = metadata.permissions().mode() & 0o7777;
        assert!(
            metadata.is_dir() || (metadata.is_file() && metadata.nlink() == 1),
            "link or special file: {}",
            path.display()
        );
        if published {
            let normalized: &[u32] = if metadata.is_dir() {
                &[0o755]
            } else {
                &[0o644, 0o755]
            };
            assert!(
                normalized.contains(&mode),
                "mode {mode:o}: {}",
                path.display()
            );
        } else {
            // Rejected staging may be private or already normalized, never shared.
            assert_eq!(mode & 0o7022, 0, "mode {mode:o}: {}", path.display());
        }
        if metadata.is_dir() {
            audit(&path, published);
        }
    }
}

#[test]
fn default_limits_match_the_specified_bounds() {
    let limits = archive::Limits::default();
    assert_eq!(
        (limits.expanded, limits.file, limits.entries),
        (2 << 30, 512 << 20, 100_000)
    );
    assert_eq!(
        (distribution::SMALL_TARGET, distribution::ARCHIVE_TARGET),
        (1 << 20, 512 << 20)
    );
}

#[test]
fn every_archive_entry_type_except_files_and_directories_is_rejected() {
    for kind in 0..=u8::MAX {
        let result = confined(&sealed(&[entry(&rooted("node"), kind, 0o644, b"")]));
        // tar reads NUL as the pre-POSIX regular-file flag. Everything else,
        // including block devices, PAX and GNU extensions, sparse files,
        // contiguous files, and unassigned flags, must fail.
        assert_eq!(
            result.is_ok(),
            matches!(kind, 0 | b'0' | b'5'),
            "entry type {kind:#04x}"
        );
    }
}

#[test]
fn unconfined_and_noncanonical_archive_names_are_rejected() {
    let mut non_utf8 = rooted("name-");
    non_utf8.push(0xff);
    let cases: Vec<(&str, Vec<u8>)> = vec![
        ("empty name", Vec::new()),
        ("release root as a file", ROOT.as_bytes().to_vec()),
        ("backslash", rooted("a\\b")),
        ("empty component", rooted("a//b")),
        ("trailing slash on a file", rooted("directory/")),
        ("non-UTF-8 name", non_utf8),
        ("leading dot", format!("./{ROOT}/file").into_bytes()),
        ("trailing parent", rooted("..")),
        (
            "case alias of the root",
            format!("{}/file", ROOT.to_uppercase()).into_bytes(),
        ),
        (
            "sibling sharing the root prefix",
            format!("{ROOT}-other/file").into_bytes(),
        ),
        ("nested receipt", rooted("data/.qleisliup-receipt.json")),
    ];
    for (case, name) in cases {
        let archive = sealed(&[entry(&name, b'0', 0o644, b"data")]);
        assert!(confined(&archive).is_err(), "accepted {case}");
    }
    // The ustar prefix field is joined before the name and is checked as well.
    for prefix in ["/absolute", "..", "other-root"] {
        let mut split = header(b"file", b'0', 0o644, 4);
        split.as_mut_bytes()[345..345 + prefix.len()].copy_from_slice(prefix.as_bytes());
        split.set_cksum();
        assert!(
            confined(&sealed(&[pack(&split, b"data")])).is_err(),
            "accepted prefix {prefix}"
        );
    }
    // A NUL ends the name field. Bytes after it are never a second path.
    let mut hidden = rooted("visible");
    hidden.extend_from_slice(b"\0/../../escape");
    confined(&sealed(&[entry(&hidden, b'0', 0o644, b"data")])).unwrap();
}

#[test]
fn archive_depth_is_bounded_at_sixty_four_components() {
    for (nested, accepted) in [(62, true), (63, false)] {
        let path = format!("{ROOT}{}/file", "/d".repeat(nested));
        assert_eq!(path.split('/').count(), nested + 2);
        let mut split = tar::Header::new_ustar();
        split.set_path(&path).unwrap();
        split.set_mode(0o644);
        split.set_size(4);
        split.set_entry_type(tar::EntryType::Regular);
        split.set_cksum();
        let result = confined(&sealed(&[pack(&split, b"data")]));
        assert_eq!(result.is_ok(), accepted, "{nested} nested directories");
    }
}

#[test]
fn privileged_and_malformed_archive_modes_are_rejected() {
    for kind in *b"05" {
        // Sticky, setgid, and setuid alone and together. File-type bits in the
        // mode field are also outside the supported permission subset.
        for mode in [0o1755, 0o2755, 0o4755, 0o7777, 0o10644, 0o100644] {
            let archive = sealed(&[entry(&rooted("node"), kind, mode, b"")]);
            assert!(
                confined(&archive).is_err(),
                "accepted mode {mode:o} for type {}",
                kind as char
            );
        }
        let mut garbage = header(&rooted("node"), kind, 0o644, 0);
        garbage.as_mut_bytes()[100..108].copy_from_slice(b"rwxr-xr\0");
        garbage.set_cksum();
        assert!(confined(&sealed(&[pack(&garbage, b"")])).is_err());
    }
}

#[test]
fn inconsistent_archive_sizes_are_rejected() {
    // Base-256 sizes: one above the per-file limit and one with every bit set.
    for size in [[0x80, 0, 0, 0, 0, 0, 0, 0x20, 0, 0, 0, 1], [0xff; 12]] {
        let mut huge = header(&rooted("file"), b'0', 0o644, 0);
        huge.as_mut_bytes()[124..136].copy_from_slice(&size);
        huge.set_cksum();
        assert!(confined(&sealed(&[pack(&huge, b"")])).is_err());
    }
    // A declared length beyond the remaining stream.
    let short = header(&rooted("file"), b'0', 0o644, 4096);
    let stream = zstd::stream::encode_all(pack(&short, b"only this").as_slice(), 1).unwrap();
    assert!(confined(&stream).is_err());
    // A directory cannot carry a payload.
    let loaded = header(&rooted("directory"), b'5', 0o755, 4);
    assert!(confined(&sealed(&[pack(&loaded, b"data")])).is_err());
}

#[test]
fn archive_paths_cannot_change_type_or_repeat() {
    let cases: [(&str, [Vec<u8>; 2]); 5] = [
        ("file then directory", [file("node"), directory("node/")]),
        ("directory then file", [directory("node/"), file("node")]),
        ("file used as a parent", [file("node"), file("node/child")]),
        (
            "implied directory then file",
            [file("node/child"), file("node")],
        ),
        (
            "repeated directory",
            [directory("node/"), directory("node")],
        ),
    ];
    for (case, blocks) in cases {
        assert!(confined(&sealed(&blocks)).is_err(), "accepted {case}");
    }
    // An explicit entry for an already implied directory is the same node.
    confined(&sealed(&[file("node/child"), directory("node/")])).unwrap();
}

#[test]
fn zstd_frames_above_the_window_limit_are_rejected() {
    // Magic, a descriptor without content size, the window descriptor, and one
    // final raw block holding a single byte.
    let frame = |exponent: u8| {
        vec![
            0x28,
            0xb5,
            0x2f,
            0xfd,
            0x00,
            exponent << 3,
            0x09,
            0x00,
            0x00,
            0x00,
        ]
    };
    // Window log 28 exceeds the 128 MiB bound.
    let error = confined(&frame(18)).unwrap_err().to_string();
    assert!(error.contains("memory"), "{error}");
    // Window log 27 decodes, and fails only because one byte is not an archive.
    let error = confined(&frame(17)).unwrap_err().to_string();
    assert!(!error.contains("memory"), "{error}");
}

/// Rewrite a header checksum so a mutated field reaches the extractor's own
/// checks instead of stopping at tar's checksum comparison.
fn checksum(block: &mut [u8]) {
    block[148..156].fill(b' ');
    let sum: u32 = block.iter().map(|byte| u32::from(*byte)).sum();
    block[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
}

#[test]
fn mutated_archives_never_escape_or_publish_unsafe_nodes() {
    // name, mode, size, type flag, link name, magic and version, prefix.
    const FIELDS: [(usize, usize); 7] = [
        (0, 100),
        (100, 8),
        (124, 12),
        (156, 1),
        (157, 100),
        (257, 8),
        (345, 155),
    ];
    let blocks = [
        directory("bin/"),
        entry(&rooted("bin/tool"), b'0', 0o755, b"#!/bin/sh\n"),
        file("toolchain.json"),
    ];
    let mut offsets = Vec::new();
    let mut original = Vec::new();
    for block in &blocks {
        offsets.push(original.len());
        original.extend_from_slice(block);
    }
    original.extend_from_slice(&[0; 1024]);
    confined(&zstd::stream::encode_all(original.as_slice(), 1).unwrap()).unwrap();

    let mut generator = Mutator::new(0x5eed_a5c1);
    let (mut accepted, mut rejected) = (0, 0);
    for _ in 0..400 {
        let mut tar = original.clone();
        for _ in 0..=generator.below(4) {
            if generator.below(4) == 0 {
                generator.mutate(&mut tar);
                continue;
            }
            let (start, length) = FIELDS[generator.below(FIELDS.len())];
            let at = offsets[generator.below(offsets.len())] + start + generator.below(length);
            if let Some(byte) = tar.get_mut(at) {
                *byte = match generator.below(4) {
                    0 => b'/',
                    1 => b'.',
                    2 => b'0' + generator.below(8) as u8,
                    _ => generator.byte(),
                };
            }
        }
        if generator.below(4) != 0 {
            for offset in &offsets {
                if let Some(block) = tar.get_mut(*offset..offset + 512) {
                    checksum(block);
                }
            }
        }
        match confined(&zstd::stream::encode_all(tar.as_slice(), 1).unwrap()) {
            Ok(()) => accepted += 1,
            Err(_) => rejected += 1,
        }
    }
    // Both outcomes must occur, or the mutations no longer reach the checks.
    assert!(
        accepted >= 10 && rejected >= 100,
        "{accepted} accepted, {rejected} rejected"
    );

    // Damage below the tar layer must fail or decode to a confined tree too.
    let compressed = zstd::stream::encode_all(original.as_slice(), 1).unwrap();
    for _ in 0..200 {
        let _ = confined(&generator.mutated(&compressed, 3));
    }
}

/// Apply `edit` to one metadata role, sign it with `keys`, and re-pin it
/// through the snapshot and timestamp so that only its own content is unusual.
fn resign(
    fixture: &Fixture,
    version: u64,
    role: &str,
    keys: &[&Ed25519KeyPair],
    edit: impl FnOnce(&mut Value),
) {
    let read = |path: &Path| -> Value { serde_json::from_slice(&fs::read(path).unwrap()).unwrap() };
    let path = fixture.metadata.join(format!("{version}.{role}.json"));
    let mut metadata = read(&path);
    edit(&mut metadata["signed"]);
    let bytes = signed(metadata["signed"].clone(), keys);
    write(&path, &bytes);
    let path = fixture.metadata.join(format!("{version}.snapshot.json"));
    let mut snapshot = read(&path);
    snapshot["signed"]["meta"][format!("{role}.json")] = meta(&bytes, version);
    let bytes = signed(snapshot["signed"].clone(), &[&fixture.keys[1]]);
    write(&path, &bytes);
    let path = fixture.metadata.join("timestamp.json");
    let mut timestamp = read(&path);
    timestamp["signed"]["meta"]["snapshot.json"] = meta(&bytes, version);
    write(
        &path,
        &signed(timestamp["signed"].clone(), &[&fixture.keys[1]]),
    );
}

fn untouched(fixture: &Fixture) {
    assert!(fixture.home.identities().unwrap().is_empty());
    let toolchains = fixture.home.path.join("toolchains");
    if toolchains.exists() {
        assert_eq!(
            fs::read_dir(&toolchains)
                .unwrap()
                .map(|entry| entry.unwrap().file_name())
                .collect::<Vec<_>>(),
            [".transactions"]
        );
        assert_eq!(
            fs::read_dir(toolchains.join(".transactions"))
                .unwrap()
                .count(),
            0
        );
    }
}

#[test]
fn delegated_roles_cannot_sign_targets_outside_their_namespace() {
    // The releases key vouches for a channel that the channels role omits.
    let fixture = Fixture::new();
    let forged = serde_json::to_vec(&json!({"schema":1,"qleisli":"9.9.9"})).unwrap();
    write(
        &fixture
            .targets
            .join(format!("{}.channels/stable.json", digest(&forged))),
        &forged,
    );
    resign(&fixture, 1, "channels", &[&fixture.keys[3]], |signed| {
        signed["targets"]
            .as_object_mut()
            .unwrap()
            .remove("channels/stable.json")
            .unwrap();
    });
    resign(&fixture, 1, "releases", &[&fixture.keys[2]], |signed| {
        signed["targets"]["channels/stable.json"] = target(&forged);
    });
    // tough checks every delegated target against its role's paths while
    // loading, so the whole refresh fails rather than only this lookup.
    rejected(fixture.install("stable"), "TUF refresh rejected");
    assert!(fixture.home.stable().is_err());
    assert!(!fixture.home.path.join("channels.json").exists());
    untouched(&fixture);

    // The channels key vouches for a release manifest that releases omits.
    let mut fixture = Fixture::new();
    fixture.bundle("0.5.0", None);
    fixture.publish(1, FUTURE, FUTURE, true);
    let manifest = "releases/0.5.0/manifest.json";
    let listed = target(&fixture.contents[manifest]);
    resign(&fixture, 1, "releases", &[&fixture.keys[2]], |signed| {
        signed["targets"]
            .as_object_mut()
            .unwrap()
            .remove(manifest)
            .unwrap();
    });
    resign(&fixture, 1, "channels", &[&fixture.keys[3]], |signed| {
        signed["targets"][manifest] = listed;
    });
    rejected(fixture.install("0.5.0"), "TUF refresh rejected");
    untouched(&fixture);
}

#[derive(Clone, Debug)]
struct Surplus {
    chunks: Arc<AtomicU64>,
}
#[async_trait::async_trait]
impl Transport for Surplus {
    async fn fetch(&self, url: Url) -> std::result::Result<TransportStream, TransportError> {
        let stream = FilesystemTransport.fetch(url.clone()).await?;
        if !url.path().ends_with(".tar.zst") {
            return Ok(stream);
        }
        let chunks = self.chunks.clone();
        // Finite, so a missing length check fails the test rather than the disk.
        let surplus = futures_util::stream::iter(0..1024).map(move |_| {
            chunks.fetch_add(1, Ordering::Relaxed);
            Ok(vec![0_u8; 65536].into())
        });
        Ok(Box::pin(stream.chain(surplus)))
    }
}

#[test]
fn a_target_stream_beyond_its_signed_length_is_abandoned_at_once() {
    let fixture = Fixture::new();
    let chunks = Arc::new(AtomicU64::new(0));
    let source = fixture.source();
    let source = Source {
        root: source.root,
        metadata: source.metadata,
        targets: source.targets,
        transport: Surplus {
            chunks: chunks.clone(),
        },
        deadlines: source.deadlines,
    };
    let result = run(
        &fixture.home,
        &Selector::parse("0.4.0").unwrap(),
        HOST,
        source,
        &|_| Ok(()),
    );
    assert!(result.is_err());
    let consumed = chunks.load(Ordering::Relaxed);
    assert!(
        (1..=2).contains(&consumed),
        "{consumed} surplus chunks were read"
    );
    untouched(&fixture);
}

#[test]
fn signed_target_lengths_outside_their_bounds_are_rejected_before_download() {
    let oversized = "invalid or oversized length";
    // Channel and manifest targets are bounded at 1 MiB, and none may be empty.
    for (selector, name, length) in [
        (
            "stable",
            "channels/stable.json",
            distribution::SMALL_TARGET as usize + 1,
        ),
        ("stable", "channels/stable.json", 0),
        (
            "0.4.0",
            "releases/0.4.0/manifest.json",
            distribution::SMALL_TARGET as usize + 1,
        ),
    ] {
        let mut fixture = Fixture::new();
        // Trailing whitespace keeps the document valid JSON when it is not empty.
        fixture.contents.get_mut(name).unwrap().resize(length, b' ');
        fixture.publish(1, FUTURE, FUTURE, true);
        rejected(fixture.install(selector), oversized);
        assert!(fixture.home.stable().is_err());
        untouched(&fixture);
    }
    // An artifact may claim at most 512 MiB, whatever its real size.
    let mut fixture = Fixture::new();
    let artifact = format!("releases/0.4.0/{HOST}.tar.zst");
    let claimed = distribution::ARCHIVE_TARGET + 1;
    let name = "releases/0.4.0/manifest.json";
    let mut manifest: Value = serde_json::from_slice(&fixture.contents[name]).unwrap();
    manifest["artifacts"][HOST]["size"] = json!(claimed);
    fixture
        .contents
        .insert(name.into(), serde_json::to_vec(&manifest).unwrap());
    fixture.publish(1, FUTURE, FUTURE, true);
    resign(&fixture, 1, "releases", &[&fixture.keys[2]], |signed| {
        signed["targets"][&artifact]["length"] = json!(claimed);
    });
    rejected(fixture.install("0.4.0"), oversized);
    untouched(&fixture);
}

#[test]
fn malformed_signed_channels_are_rejected_without_recording_an_observation() {
    for channel in [
        r#"{"schema":1,"qleisli":"1.0.0-rc.1"}"#,
        r#"{"schema":1,"qleisli":"1.0.0+build"}"#,
        r#"{"schema":1,"qleisli":"01.0.0"}"#,
        r#"{"schema":1,"qleisli":"stable"}"#,
        r#"{"schema":1,"qleisli":"../0.4.0"}"#,
        r#"{"schema":2,"qleisli":"0.4.0"}"#,
        r#"{"schema":1,"qleisli":"0.4.0","mirror":"elsewhere"}"#,
        r#"{"schema":1}"#,
        r#"{"schema":1,"qleisli":null}"#,
        "[]",
        "not json",
    ] {
        let mut fixture = Fixture::new();
        fixture
            .contents
            .insert("channels/stable.json".into(), channel.as_bytes().to_vec());
        fixture.publish(1, FUTURE, FUTURE, true);
        assert!(fixture.install("stable").is_err(), "accepted {channel}");
        assert!(fixture.home.stable().is_err(), "observed {channel}");
        assert!(!fixture.home.path.join("channels.json").exists());
        untouched(&fixture);
    }
}

#[test]
fn a_rejected_snapshot_is_not_persisted_and_does_not_poison_later_refreshes() {
    let fixture = Fixture::new();
    fixture.install("stable").unwrap();
    fixture.publish(2, FUTURE, FUTURE, true);
    // The timestamp pins this snapshot's digest, but its signature is wrong.
    let path = fixture.metadata.join("2.snapshot.json");
    let mut snapshot: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    snapshot["signed"]["meta"]["targets.json"]["version"] = json!(7);
    snapshot["signatures"][0]["sig"] = json!("00".repeat(64));
    let forged = serde_json::to_vec(&snapshot).unwrap();
    write(&path, &forged);
    let timestamp = signed(
        json!({"_type":"timestamp","spec_version":"1.0.0","version":2,"expires":FUTURE,"meta":{"snapshot.json":meta(&forged,2)}}),
        &[&fixture.keys[1]],
    );
    write(&fixture.metadata.join("timestamp.json"), &timestamp);
    rejected(fixture.install("stable"), "TUF refresh rejected");
    let persisted: Value =
        serde_json::from_slice(&fs::read(fixture.current().join("snapshot.json")).unwrap())
            .unwrap();
    assert_eq!(persisted["signed"]["version"], 1);
    assert_eq!(persisted["signed"]["meta"]["targets.json"]["version"], 1);
    assert_ne!(persisted["signatures"][0]["sig"], json!("00".repeat(64)));
    fixture.publish(3, FUTURE, FUTURE, true);
    fixture.install("stable").unwrap();
}

#[test]
fn root_update_chains_are_followed_and_capped() {
    let chain = |fixture: &Fixture, last: u64| {
        for version in 2..=last {
            write(
                &fixture.metadata.join(format!("{version}.root.json")),
                &root(version, &fixture.keys[0], &[&fixture.keys[0]]),
            );
        }
    };
    let fixture = Fixture::new();
    chain(&fixture, 21);
    fixture.install("stable").unwrap();
    let persisted: Value =
        serde_json::from_slice(&fs::read(fixture.current().join("root.json")).unwrap()).unwrap();
    assert_eq!(persisted["signed"]["version"], 21);

    // One more than 1,024 sequential updates in a single refresh.
    let fixture = Fixture::new();
    chain(&fixture, 1026);
    rejected(fixture.install("stable"), "TUF refresh rejected");
    untouched(&fixture);
}

fn quorum_root(
    version: u64,
    root_keys: [&Ed25519KeyPair; 2],
    targets_keys: [&Ed25519KeyPair; 2],
    online: &Ed25519KeyPair,
    signers: &[&Ed25519KeyPair],
) -> Vec<u8> {
    let keys: BTreeMap<_, _> = root_keys
        .iter()
        .chain(&targets_keys)
        .chain([&online])
        .map(|key| (key_id(key), key.tuf_key()))
        .collect();
    let ids = |keys: [&Ed25519KeyPair; 2]| [key_id(keys[0]), key_id(keys[1])];
    signed(
        json!({"_type":"root","spec_version":"1.0.0","version":version,"expires":FUTURE,"consistent_snapshot":true,"keys":keys,"roles":{
            "root":{"keyids":ids(root_keys),"threshold":2},
            "targets":{"keyids":ids(targets_keys),"threshold":2},
            "snapshot":{"keyids":[key_id(online)],"threshold":1},
            "timestamp":{"keyids":[key_id(online)],"threshold":1}
        }}),
        signers,
    )
}

#[test]
fn quorum_roles_reject_metadata_signed_below_their_threshold() {
    // The planned production shape: offline two-key quorums for root and
    // targets, and a separate online key for snapshot and timestamp.
    let (first, second, third, fourth, next) = (key(31), key(32), key(33), key(34), key(35));
    let mut fixture = Fixture::new();
    let online = key(12);
    fixture.root = quorum_root(
        1,
        [&first, &second],
        [&third, &fourth],
        &online,
        &[&first, &second],
    );
    resign(&fixture, 1, "targets", &[&third], |_| ());
    rejected(fixture.install("stable"), "TUF refresh rejected");
    untouched(&fixture);
    resign(&fixture, 1, "targets", &[&third, &fourth], |_| ());
    fixture.install("stable").unwrap();

    // Rotating one root key needs the old quorum as well as the new one.
    let rotated = |signers: &[&Ed25519KeyPair]| {
        quorum_root(2, [&first, &next], [&third, &fourth], &online, signers)
    };
    write(
        &fixture.metadata.join("2.root.json"),
        &rotated(&[&first, &next]),
    );
    rejected(fixture.install("stable"), "TUF refresh rejected");
    write(
        &fixture.metadata.join("2.root.json"),
        &rotated(&[&first, &second, &next]),
    );
    fixture.install("stable").unwrap();
    let persisted: Value =
        serde_json::from_slice(&fs::read(fixture.current().join("root.json")).unwrap()).unwrap();
    assert_eq!(persisted["signed"]["version"], 2);
}

#[test]
fn mutated_release_manifests_never_bind_another_version_host_or_artifact() {
    let fixture = Fixture::new();
    let original = &fixture.contents["releases/0.4.0/manifest.json"];
    let version = ExactVersion::parse("0.4.0").unwrap();
    let mut generator = Mutator::new(0x5eed_3e1e);
    let mut accepted = 0;
    for _ in 0..50_000 {
        let bytes = generator.mutated(original, 3);
        let Ok(release) = serde_json::from_slice::<Release>(&bytes) else {
            continue;
        };
        let Ok(manifest) = release.manifest(Path::new("manifest.json"), &version, HOST) else {
            continue;
        };
        accepted += 1;
        assert_eq!(
            (manifest.qleisli.as_str(), manifest.host.as_str()),
            ("0.4.0", HOST)
        );
        for (host, artifact) in &release.artifacts {
            assert!(HOSTS.contains(&host.as_str()));
            assert_eq!(artifact.target, format!("releases/0.4.0/{host}.tar.zst"));
            assert!(crate::state::sha256(&artifact.sha256) && artifact.size > 0);
        }
    }
    assert!(accepted > 0);
}

#[test]
fn semantic_changes_to_installed_records_are_detected() {
    let fixture = Fixture::new();
    let version = fixture.install("0.4.0").unwrap();
    let inspect = || {
        Toolchain::release(
            &fixture.home,
            &version,
            HOST,
            &fixture.home.ledger().unwrap(),
        )
    };
    let mut generator = Mutator::new(0x5eed_4ece);

    // Every receipt field is bound to the manifest or the remembered identity.
    let path = fixture.final_path("0.4.0").join(".qleisliup-receipt.json");
    let original = fs::read(&path).unwrap();
    let recorded: Value = serde_json::from_slice(&original).unwrap();
    let (mut same, mut changed) = (0, 0);
    for _ in 0..3_000 {
        let bytes = generator.mutated(&original, 2);
        fs::write(&path, &bytes).unwrap();
        if serde_json::from_slice::<Value>(&bytes).is_ok_and(|value| value == recorded) {
            same += 1;
        } else {
            changed += 1;
            assert!(
                inspect().is_err(),
                "accepted {}",
                String::from_utf8_lossy(&bytes)
            );
        }
    }
    assert!(same > 0 && changed > 0, "{same} same, {changed} changed");
    fs::write(&path, &original).unwrap();
    inspect().unwrap();

    // The receipt binds every manifest field except the two provenance commits.
    let path = fixture.final_path("0.4.0").join("toolchain.json");
    let original = fs::read(&path).unwrap();
    let expected: Manifest = serde_json::from_slice(&original).unwrap();
    let mut accepted = 0;
    for _ in 0..3_000 {
        fs::write(&path, generator.mutated(&original, 2)).unwrap();
        let Ok(toolchain) = inspect() else { continue };
        accepted += 1;
        let mut found = toolchain.manifest.unwrap();
        found.compiler_commit.clone_from(&expected.compiler_commit);
        found.verifier_commit.clone_from(&expected.verifier_commit);
        assert_eq!(found, expected);
    }
    assert!(accepted > 0);
}

/// Serves the fixture until a matching request arrives, then stops making
/// progress: either the response never starts, or its body never ends.
#[derive(Clone, Debug)]
struct Stalling {
    suffix: &'static str,
    body: bool,
    stalled: Arc<AtomicU64>,
}
#[async_trait::async_trait]
impl Transport for Stalling {
    async fn fetch(&self, url: Url) -> std::result::Result<TransportStream, TransportError> {
        if !url.path().ends_with(self.suffix) {
            return FilesystemTransport.fetch(url).await;
        }
        self.stalled.fetch_add(1, Ordering::Relaxed);
        if !self.body {
            return std::future::pending().await;
        }
        let stream = FilesystemTransport.fetch(url).await?;
        Ok(Box::pin(
            stream.take(1).chain(futures_util::stream::pending()),
        ))
    }
}

/// Install on another thread, so that a missing deadline fails the test
/// instead of hanging it. Returns how many requests stalled.
fn stalled_install(
    fixture: &Fixture,
    version: &str,
    (suffix, body): (&'static str, bool),
    deadlines: distribution::Deadlines,
) -> (Result<ExactVersion>, u64) {
    let stalled = Arc::new(AtomicU64::new(0));
    let source = fixture.source();
    let source = Source {
        root: source.root,
        metadata: source.metadata,
        targets: source.targets,
        transport: Stalling {
            suffix,
            body,
            stalled: stalled.clone(),
        },
        deadlines,
    };
    let home = fixture.home.clone();
    let selector = Selector::parse(version).unwrap();
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || sender.send(run(&home, &selector, HOST, source, &|_| Ok(()))));
    let result = receiver
        .recv_timeout(std::time::Duration::from_secs(30))
        .expect("the installation ignored its deadline");
    (result, stalled.load(Ordering::Relaxed))
}

#[test]
fn a_stalled_refresh_ends_at_its_deadline_and_publishes_no_metadata() {
    let mut fixture = Fixture::new();
    fixture.install("0.4.0").unwrap();
    let generation = fixture.current();
    let committed = fs::read(generation.join("timestamp.json")).unwrap();
    fixture.bundle("0.5.0", None);
    fixture.publish(2, FUTURE, FUTURE, true);
    let deadlines = distribution::Deadlines {
        refresh: std::time::Duration::from_millis(300),
        ..Default::default()
    };
    let state = fixture.home.path.join("metadata/official");
    // A request that never answers, bodies that never end, and a stall after
    // tough has already written newer authenticated metadata to its datastore.
    for case in [
        ("timestamp.json", false),
        ("timestamp.json", true),
        ("2.snapshot.json", true),
        ("2.releases.json", false),
    ] {
        let (result, stalled) = stalled_install(&fixture, "0.5.0", case, deadlines);
        rejected(result, "TUF refresh exceeded its 0.300-second deadline");
        assert_eq!(stalled, 1, "{case:?}");
        // Nothing from the abandoned refresh became trusted state.
        assert_eq!(fixture.current(), generation, "{case:?}");
        assert_eq!(
            fs::read(generation.join("timestamp.json")).unwrap(),
            committed
        );
        let mut names: Vec<_> = fs::read_dir(&state)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        names.sort();
        assert_eq!(names, ["current.json", "generations"], "{case:?}");
        assert!(fixture.final_path("0.4.0").is_dir());
        assert!(!fixture.final_path("0.5.0").exists());
    }
    // The mutation lock was released and the committed state still refreshes.
    assert_eq!(fixture.install("0.5.0").unwrap().to_string(), "0.5.0");
    assert_ne!(fixture.current(), generation);
}

#[test]
fn a_stalled_target_ends_at_its_deadline_and_the_installation_can_be_retried() {
    let fixture = Fixture::new();
    let deadlines = distribution::Deadlines {
        target: std::time::Duration::from_millis(300),
        ..Default::default()
    };
    for case in [
        ("manifest.json", false),
        (".tar.zst", false),
        (".tar.zst", true),
    ] {
        let (result, stalled) = stalled_install(&fixture, "0.4.0", case, deadlines);
        rejected(result, "exceeded its 0.300-second download deadline");
        assert_eq!(stalled, 1, "{case:?}");
        untouched(&fixture);
        // The refresh itself completed, so its generation stays committed.
        assert!(fixture.current().join("timestamp.json").is_file());
    }
    assert_eq!(fixture.install("0.4.0").unwrap().to_string(), "0.4.0");
}
