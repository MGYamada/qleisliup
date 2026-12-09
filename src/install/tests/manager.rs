//! Stage 4 uses the same isolated TUF repository as toolchain installation.
use super::*;
use crate::manager::{self as lifecycle, Boundary as Step, Mode};
use std::os::unix::fs::{MetadataExt, symlink};
use std::process::Command;
use std::sync::{Mutex, OnceLock};

const PROXIES: [&str; 9] = [
    "qli", "qleisli", "qargo", "qlippy", "qlifmt", "qlidoc", "qlirgo", "qlinties", "qlilint",
];
type NativeCache = BTreeMap<(String, String), Vec<u8>>;
static NATIVE: OnceLock<Mutex<NativeCache>> = OnceLock::new();

fn native(version: &str, behavior: &str) -> Vec<u8> {
    let mut cache = NATIVE
        .get_or_init(|| Mutex::new(BTreeMap::new()))
        .lock()
        .unwrap();
    cache
        .entry((version.into(), behavior.into()))
        .or_insert_with(|| {
            let temporary = tempfile::tempdir().unwrap();
            let path = temporary.path().join("manager");
            let output = Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
                .args(["--edition=2024", "--crate-name", "manager_fixture"])
                .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/manager_tool.rs"))
                .arg("-o")
                .arg(&path)
                .env("QLEISLIUP_FIXTURE_MANAGER_VERSION", version)
                .env("QLEISLIUP_FIXTURE_MANAGER_BEHAVIOR", behavior)
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            fs::read(path).unwrap()
        })
        .clone()
}
fn host() -> &'static str {
    crate::identity::current_host().unwrap()
}
fn manager_path(fixture: &Fixture) -> PathBuf {
    fixture.home.path.join("bin/qleisliup")
}
fn update_mode(fixture: &Fixture, version: &str) -> Mode {
    Mode::Update {
        running: manager_path(fixture),
        version: ExactVersion::parse(version).unwrap(),
    }
}
fn manager_release(fixture: &mut Fixture, version: &str, bytes: Vec<u8>) {
    let target = format!("qleisliup/{version}/{}/qleisliup", host());
    let manifest = json!({"schema":1,"qleisliup":version,"artifacts":{host():{
        "target":target,"sha256":digest(&bytes),"size":bytes.len()
    }}});
    fixture.contents.insert(target, bytes);
    fixture.contents.insert(
        format!("qleisliup/{version}/manifest.json"),
        serde_json::to_vec(&manifest).unwrap(),
    );
    fixture.contents.insert(
        "channels/qleisliup-stable.json".into(),
        serde_json::to_vec(&json!({"schema":1,"qleisliup":version})).unwrap(),
    );
}
fn refresh(fixture: &mut Fixture, version: &str, metadata_version: u64) {
    manager_release(fixture, version, native(version, "valid"));
    fixture.publish(metadata_version, FUTURE, FUTURE, true);
}
fn apply(fixture: &Fixture, mode: Mode) -> Result<ExactVersion> {
    lifecycle::run(&fixture.home, host(), mode, fixture.source(), &|_| Ok(()))
}
fn bootstrapped() -> Fixture {
    let mut fixture = Fixture::new();
    refresh(&mut fixture, "0.1.0", 1);
    apply(&fixture, Mode::Bootstrap).unwrap();
    fixture
}
// Rewrite a bootstrapped home into what qleisliup 0.1.6 published: a schema 2
// ownership marker, eight proxy links without `qlilint`, and the manager
// identity in the legacy ledger file. Returns the marker bytes.
fn rewrite_as_schema_2_layout(fixture: &Fixture) -> Vec<u8> {
    let bin = fixture.home.path.join("bin");
    fs::remove_file(bin.join("qlilint")).unwrap();
    let marker = format!(r#"{{"schema":2,"host":"{}","authenticated":true}}"#, host()).into_bytes();
    write(&bin.join(".qleisliup-managed.json"), &marker);
    let managers = fixture.home.manager_identities().unwrap();
    fs::remove_dir_all(fixture.home.path.join("identities")).unwrap();
    write(
        &fixture.home.path.join("identities.json"),
        &serde_json::to_vec(&json!({"schema":1,"releases":{},"managers":managers})).unwrap(),
    );
    marker
}
fn missing(fixture: &Fixture, names: &str) -> Option<String> {
    Some(format!(
        "note: {} has no proxy link for: {names}\nnote: self update never adds proxy links; to add one, run `ln -s qleisliup <name>` in that directory\n",
        fixture.home.path.join("bin").display()
    ))
}
fn contents(path: &Path) -> BTreeMap<String, Vec<u8>> {
    fs::read_dir(path)
        .unwrap()
        .map(|entry| {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_str().unwrap().to_owned();
            let bytes = if fs::symlink_metadata(&path)
                .unwrap()
                .file_type()
                .is_symlink()
            {
                fs::read_link(&path)
                    .unwrap()
                    .as_os_str()
                    .as_encoded_bytes()
                    .to_vec()
            } else {
                fs::read(&path).unwrap()
            };
            (name, bytes)
        })
        .collect()
}

fn assert_owned_permissions(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let metadata = fs::symlink_metadata(path).unwrap();
    if !metadata.is_dir() {
        return;
    }
    let mode = metadata.permissions().mode() & 0o777;
    assert_eq!(
        mode & 0o022,
        0,
        "shared-writable owned directory: {}",
        path.display()
    );
    let name = path.file_name().unwrap().as_encoded_bytes();
    if [
        b"work-".as_slice(),
        b"state-",
        b"install-",
        b"uninstall-",
        b".qleisliup-manager-",
    ]
    .iter()
    .any(|prefix| files::generated_name(name, prefix))
    {
        assert_eq!(
            mode,
            0o700,
            "non-private staging directory: {}",
            path.display()
        );
    }
    for entry in fs::read_dir(path).unwrap() {
        assert_owned_permissions(&entry.unwrap().path());
    }
}

#[test]
fn permissive_umask_lifecycle_child() {
    use std::os::unix::fs::PermissionsExt;
    if std::env::var_os("QLEISLIUP_UNIT_UMASK").is_none() {
        return;
    }
    let mut fixture = Fixture::new();
    fixture.home.path = fixture.home.path.parent().unwrap().join("new-parent/home");
    run(
        &fixture.home,
        &Selector::parse("stable").unwrap(),
        HOST,
        fixture.source(),
        &|_| {
            assert_owned_permissions(&fixture.home.path);
            Ok(())
        },
    )
    .unwrap();
    for relative in [
        "",
        "metadata",
        "metadata/official",
        "metadata/official/generations",
        "toolchains",
        "toolchains/.transactions",
    ] {
        assert_eq!(
            fs::metadata(fixture.home.path.join(relative))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o700
        );
    }
    assert_eq!(
        fs::metadata(fixture.home.path.parent().unwrap())
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o700
    );
    refresh(&mut fixture, "0.1.0", 2);
    lifecycle::run(
        &fixture.home,
        host(),
        Mode::Bootstrap,
        fixture.source(),
        &|_| {
            assert_owned_permissions(&fixture.home.path);
            Ok(())
        },
    )
    .unwrap();
    assert_eq!(
        fs::metadata(fixture.home.path.join("bin"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o700
    );
    refresh(&mut fixture, "0.2.0", 3);
    lifecycle::run(
        &fixture.home,
        host(),
        update_mode(&fixture, "0.1.0"),
        fixture.source(),
        &|_| {
            assert_owned_permissions(&fixture.home.path);
            Ok(())
        },
    )
    .unwrap();
    crate::install::uninstall(&fixture.home, &ExactVersion::parse("0.4.0").unwrap(), HOST).unwrap();
    assert_owned_permissions(&fixture.home.path);
}

#[test]
fn lifecycle_stays_private_with_permissive_umask() {
    // Set umask only in an isolated shell child, never in the threaded harness.
    let output = Command::new("/bin/sh")
        .args(["-c", "umask 000; exec \"$@\"", "sh"])
        .arg(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "install::tests::manager::permissive_umask_lifecycle_child",
            "--nocapture",
        ])
        .env("QLEISLIUP_UNIT_UMASK", "1")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn self_update_rejects_shared_writable_owned_bin_before_network_access() {
    use std::os::unix::fs::PermissionsExt;
    let fixture = bootstrapped();
    let bin = fixture.home.path.join("bin");
    let before = contents(&bin);
    fs::set_permissions(&bin, fs::Permissions::from_mode(0o777)).unwrap();
    fixture.requests.store(0, Ordering::SeqCst);
    rejected(
        apply(&fixture, update_mode(&fixture, "0.1.0")),
        "must not be group- or world-writable",
    );
    assert_eq!(fixture.requests.load(Ordering::SeqCst), 0);
    assert_eq!(contents(&bin), before);
}

#[test]
fn bootstrap_publishes_a_complete_manager_and_both_proxy_families() {
    let mut fixture = Fixture::new();
    let shell = fixture.home.path.parent().unwrap().join("shell.rc");
    write(&shell, b"untouched shell settings");
    refresh(&mut fixture, "0.1.0", 1);
    let version = apply(&fixture, Mode::Bootstrap).unwrap();
    assert_eq!(version.to_string(), "0.1.0");
    assert_eq!(
        fs::read(manager_path(&fixture)).unwrap(),
        native("0.1.0", "valid")
    );
    for proxy in PROXIES {
        assert_eq!(
            fs::read_link(fixture.home.path.join("bin").join(proxy)).unwrap(),
            Path::new("qleisliup")
        );
        let output = Command::new(fixture.home.path.join("bin").join(proxy))
            .arg("--version")
            .output()
            .unwrap();
        assert!(output.status.success());
        assert_eq!(output.stdout, b"qleisliup 0.1.0\n");
    }
    assert_eq!(lifecycle::missing_proxy_notice(&fixture.home), None);
    assert!(!fixture.home.path.join("toolchains").exists());
    assert!(!fixture.home.path.join("settings.json").exists());
    assert!(!fixture.home.path.join("links.json").exists());
    assert!(fixture.home.identities().unwrap().is_empty());
    assert_eq!(fixture.home.manager_identities().unwrap().len(), 1);
    assert_eq!(fs::read(shell).unwrap(), b"untouched shell settings");
}

#[test]
fn self_update_accepts_legacy_ownership_and_preserves_its_proxy_layout() {
    let mut fixture = bootstrapped();
    let bin = fixture.home.path.join("bin");
    let marker = bin.join(".qleisliup-managed.json");
    let ownership =
        serde_json::to_vec(&json!({"schema":1,"host":host(),"authenticated":true})).unwrap();
    write(&marker, &ownership);
    for tool in ["qlirgo", "qlinties", "qlilint"] {
        fs::remove_file(bin.join(tool)).unwrap();
    }
    refresh(&mut fixture, "0.1.1", 2);
    apply(&fixture, update_mode(&fixture, "0.1.0")).unwrap();
    assert_eq!(fs::read(marker).unwrap(), ownership);
    for tool in ["qlirgo", "qlinties", "qlilint"] {
        assert!(fs::symlink_metadata(bin.join(tool)).is_err());
    }
    assert_eq!(
        lifecycle::missing_proxy_notice(&fixture.home),
        missing(&fixture, "qlirgo, qlinties, qlilint")
    );
}

#[test]
fn self_update_names_missing_proxies_and_preserves_a_schema_2_layout() {
    let mut fixture = Fixture::new();
    refresh(&mut fixture, "0.1.6", 1);
    apply(&fixture, Mode::Bootstrap).unwrap();
    let marker = rewrite_as_schema_2_layout(&fixture);
    let bin = fixture.home.path.join("bin");
    let ledger = fs::read(fixture.home.path.join("identities.json")).unwrap();
    let mut layout = contents(&bin);
    assert_eq!(layout.len(), 10); // The manager, eight links, and the marker.
    refresh(&mut fixture, "0.1.7", 2);
    for running in ["0.1.6", "0.1.7"] {
        // The second pass is a same-version update, which reports as well.
        assert_eq!(
            apply(&fixture, update_mode(&fixture, running))
                .unwrap()
                .to_string(),
            "0.1.7"
        );
        layout.insert("qleisliup".into(), native("0.1.7", "valid"));
        assert_eq!(contents(&bin), layout);
        assert_eq!(layout[".qleisliup-managed.json"], marker);
        assert_eq!(
            fs::read(fixture.home.path.join("identities.json")).unwrap(),
            ledger
        );
        assert_eq!(
            lifecycle::missing_proxy_notice(&fixture.home),
            missing(&fixture, "qlilint")
        );
    }
    // The documented recovery quiets the notice. The marker stays at schema 2
    // and the layout remains updatable with the extra link in place.
    symlink("qleisliup", bin.join("qlilint")).unwrap();
    assert_eq!(lifecycle::missing_proxy_notice(&fixture.home), None);
    refresh(&mut fixture, "0.1.8", 3);
    apply(&fixture, update_mode(&fixture, "0.1.7")).unwrap();
    assert_eq!(lifecycle::missing_proxy_notice(&fixture.home), None);
    assert_eq!(
        fs::read(bin.join(".qleisliup-managed.json")).unwrap(),
        marker
    );
    assert_eq!(
        fs::read_link(bin.join("qlilint")).unwrap(),
        Path::new("qleisliup")
    );
}

#[test]
fn self_update_neither_reports_nor_replaces_an_existing_command_at_a_proxy_name() {
    let occupants: [fn(&Path); 3] = [
        |path| write(path, b"#!/bin/sh\necho an unrelated command\n"),
        |path| symlink("/nonexistent/elsewhere", path).unwrap(),
        |path| fs::create_dir(path).unwrap(),
    ];
    for occupy in occupants {
        let mut fixture = Fixture::new();
        refresh(&mut fixture, "0.1.6", 1);
        apply(&fixture, Mode::Bootstrap).unwrap();
        rewrite_as_schema_2_layout(&fixture);
        let name = fixture.home.path.join("bin/qlilint");
        occupy(&name);
        let before = fs::symlink_metadata(&name).unwrap();
        refresh(&mut fixture, "0.1.7", 2);
        apply(&fixture, update_mode(&fixture, "0.1.6")).unwrap();
        assert_eq!(lifecycle::missing_proxy_notice(&fixture.home), None);
        let after = fs::symlink_metadata(&name).unwrap();
        assert_eq!(after.ino(), before.ino());
        assert_eq!(after.file_type(), before.file_type());
    }
}

#[test]
fn self_update_preserves_proxies_and_toolchain_state_and_same_version_checks_republication() {
    let mut fixture = bootstrapped();
    fixture.install("stable").unwrap();
    crate::selection::set_default(&fixture.home, &ExactVersion::parse("0.4.0").unwrap(), HOST)
        .unwrap();
    let settings = fs::read(fixture.home.path.join("settings.json")).unwrap();
    let releases = fixture.home.identities().unwrap();
    let marker = fs::read(fixture.home.path.join("bin/.qleisliup-managed.json")).unwrap();
    let inodes: Vec<_> = PROXIES
        .iter()
        .map(|name| {
            fs::symlink_metadata(fixture.home.path.join("bin").join(name))
                .unwrap()
                .ino()
        })
        .collect();
    let old_inode = fs::metadata(manager_path(&fixture)).unwrap().ino();
    refresh(&mut fixture, "0.2.0", 2);
    apply(&fixture, update_mode(&fixture, "0.1.0")).unwrap();
    assert_ne!(
        fs::metadata(manager_path(&fixture)).unwrap().ino(),
        old_inode
    );
    assert_eq!(
        fs::read(manager_path(&fixture)).unwrap(),
        native("0.2.0", "valid")
    );
    assert_eq!(
        fs::read(fixture.home.path.join("settings.json")).unwrap(),
        settings
    );
    assert_eq!(fixture.home.identities().unwrap(), releases);
    assert_eq!(
        fs::read(fixture.home.path.join("bin/.qleisliup-managed.json")).unwrap(),
        marker
    );
    assert_eq!(fixture.home.manager_identities().unwrap().len(), 2);
    for (name, inode) in PROXIES.iter().zip(inodes) {
        assert_eq!(
            fs::symlink_metadata(fixture.home.path.join("bin").join(name))
                .unwrap()
                .ino(),
            inode
        );
    }
    assert_eq!(fixture.home.stable().unwrap().to_string(), "0.4.0");
    let now = fs::metadata(manager_path(&fixture)).unwrap().ino();
    apply(&fixture, update_mode(&fixture, "0.2.0")).unwrap();
    assert_eq!(fs::metadata(manager_path(&fixture)).unwrap().ino(), now);
    let requests = fixture.requests.load(Ordering::Relaxed);
    rejected(
        apply(&fixture, update_mode(&fixture, "0.1.0")),
        "differs from its recorded",
    );
    assert_eq!(fixture.requests.load(Ordering::Relaxed), requests);
    manager_release(&mut fixture, "0.2.0", native("0.2.0", "exit"));
    fixture.publish(3, FUTURE, FUTURE, true);
    rejected(
        apply(&fixture, update_mode(&fixture, "0.2.0")),
        "republication",
    );
}

#[test]
fn unsupported_external_and_occupied_destinations_fail_before_fetch_or_state_creation() {
    let fixture = Fixture::new();
    assert!(
        lifecycle::run(
            &fixture.home,
            "aarch64-unknown-linux-musl",
            Mode::Bootstrap,
            fixture.source(),
            &|_| Ok(())
        )
        .is_err()
    );
    let external = Mode::Update {
        running: fixture._temp.path().join("external"),
        version: ExactVersion::parse("0.1.0").unwrap(),
    };
    rejected(apply(&fixture, external), "original installation method");
    assert!(!fixture.home.path.exists());
    write(&fixture.home.path.join("bin/unrelated"), b"keep me");
    rejected(apply(&fixture, Mode::Bootstrap), "absent bin destination");
    assert_eq!(
        fs::read(fixture.home.path.join("bin/unrelated")).unwrap(),
        b"keep me"
    );
    assert_eq!(fixture.requests.load(Ordering::Relaxed), 0);
    assert!(!fixture.home.path.join(".mutation-lock").exists());
}

#[test]
fn ownership_rejects_modified_symlink_hardlink_or_misdirected_installations_offline() {
    for case in 0..6 {
        let fixture = bootstrapped();
        let path = manager_path(&fixture);
        match case {
            0 => write(&path, b"modified"),
            1 => {
                let saved = fixture.home.path.join("saved");
                fs::rename(&path, &saved).unwrap();
                symlink(&saved, &path).unwrap();
            }
            2 => fs::hard_link(&path, fixture.home.path.join("outside")).unwrap(),
            3 => write(
                &fixture.home.path.join("bin/.qleisliup-managed.json"),
                br#"{"schema":1,"host":"wrong","authenticated":true}"#,
            ),
            4 => {
                let proxy = fixture.home.path.join("bin/qli");
                fs::remove_file(&proxy).unwrap();
                symlink("../external", &proxy).unwrap();
            }
            5 => fs::remove_file(fixture.home.path.join("bin/.qleisliup-managed.json")).unwrap(),
            _ => unreachable!(),
        }
        let requests = fixture.requests.load(Ordering::Relaxed);
        assert!(
            apply(&fixture, update_mode(&fixture, "0.1.0")).is_err(),
            "accepted case {case}"
        );
        assert_eq!(fixture.requests.load(Ordering::Relaxed), requests);
    }
}

#[test]
fn managed_executable_path_aliases_allow_self_update() {
    for case in 0..3 {
        let mut fixture = bootstrapped();
        let manager = manager_path(&fixture);
        let running = match case {
            0 => {
                let alias = fixture._temp.path().join("entry");
                symlink(&manager, &alias).unwrap();
                alias
            }
            1 => {
                let alias = fixture._temp.path().join("alias-bin");
                symlink(manager.parent().unwrap(), &alias).unwrap();
                alias.join("qleisliup")
            }
            _ => {
                let alias = manager.with_file_name("QLEISLIUP");
                if !alias.exists() {
                    continue; // This filesystem preserves case distinctions.
                }
                alias
            }
        };
        refresh(&mut fixture, "0.2.0", 2);
        apply(
            &fixture,
            Mode::Update {
                running,
                version: ExactVersion::parse("0.1.0").unwrap(),
            },
        )
        .unwrap();
        assert_eq!(fs::read(manager).unwrap(), native("0.2.0", "valid"));
    }
}

#[test]
fn every_prepublication_failure_preserves_the_old_manager_and_allows_retry() {
    for failed in [
        Step::Metadata,
        Step::Channel,
        Step::Manifest,
        Step::Download,
        Step::Verify,
        Step::Identity,
        Step::Publish,
    ] {
        let mut fixture = bootstrapped();
        let bin = fixture.home.path.join("bin");
        let before = contents(&bin);
        refresh(&mut fixture, "0.2.0", 2);
        rejected(
            lifecycle::run(
                &fixture.home,
                host(),
                update_mode(&fixture, "0.1.0"),
                fixture.source(),
                &|step| {
                    if step == failed {
                        Err(Error::operational("injected manager failure"))
                    } else {
                        Ok(())
                    }
                },
            ),
            "injected manager failure",
        );
        assert_eq!(contents(&bin), before, "changed manager at {failed:?}");
        let output = Command::new(manager_path(&fixture))
            .arg("--version")
            .output()
            .unwrap();
        assert_eq!(output.stdout, b"qleisliup 0.1.0\n");
        apply(&fixture, update_mode(&fixture, "0.1.0")).unwrap();
        assert_eq!(
            fs::read(manager_path(&fixture)).unwrap(),
            native("0.2.0", "valid")
        );
    }
}

#[test]
fn bootstrap_failure_never_publishes_partial_bin_and_can_retry() {
    for failed in [
        Step::Metadata,
        Step::Channel,
        Step::Manifest,
        Step::Download,
        Step::Verify,
        Step::Identity,
        Step::Publish,
    ] {
        let mut fixture = Fixture::new();
        refresh(&mut fixture, "0.1.0", 1);
        assert!(
            lifecycle::run(
                &fixture.home,
                host(),
                Mode::Bootstrap,
                fixture.source(),
                &|step| {
                    if step == failed {
                        Err(Error::operational("injected bootstrap failure"))
                    } else {
                        Ok(())
                    }
                }
            )
            .is_err()
        );
        assert!(
            !fixture.home.path.join("bin").exists(),
            "partial bin at {failed:?}"
        );
        apply(&fixture, Mode::Bootstrap).unwrap();
    }
}

#[test]
fn authenticated_invalid_managers_and_manifest_bindings_preserve_the_old_executable() {
    for case in 0..10 {
        let mut fixture = bootstrapped();
        let before = contents(&fixture.home.path.join("bin"));
        let bytes = match case {
            0 => b"#!/bin/sh\necho qleisliup 0.2.0\n".to_vec(),
            1 => native("0.1.0", "valid"),
            2 => native("0.2.0", "noise"),
            3 => native("0.2.0", "exit"),
            9 => native("0.2.0", "hang"),
            _ => native("0.2.0", "valid"),
        };
        manager_release(&mut fixture, "0.2.0", bytes);
        if (4..9).contains(&case) {
            let name = "qleisliup/0.2.0/manifest.json";
            let mut manifest: Value = serde_json::from_slice(&fixture.contents[name]).unwrap();
            match case {
                4 => manifest["qleisliup"] = json!("0.3.0"),
                5 => manifest["artifacts"][host()]["target"] = json!("qleisliup/other/manager"),
                6 => manifest["artifacts"][host()]["sha256"] = json!("f".repeat(64)),
                7 => manifest["artifacts"][host()]["size"] = json!(128 * 1024 * 1024 + 1),
                8 => manifest["artifacts"] = json!({}),
                _ => unreachable!(),
            }
            fixture
                .contents
                .insert(name.into(), serde_json::to_vec(&manifest).unwrap());
        }
        fixture.publish(2, FUTURE, FUTURE, true);
        assert!(
            apply(&fixture, update_mode(&fixture, "0.1.0")).is_err(),
            "accepted case {case}"
        );
        assert_eq!(contents(&fixture.home.path.join("bin")), before);
        assert_eq!(fixture.home.manager_identities().unwrap().len(), 1);
    }
}

#[test]
fn manager_channel_downgrade_and_expired_tuf_metadata_preserve_the_manager() {
    let mut fixture = bootstrapped();
    refresh(&mut fixture, "0.2.0", 2);
    apply(&fixture, update_mode(&fixture, "0.1.0")).unwrap();
    let before = contents(&fixture.home.path.join("bin"));
    refresh(&mut fixture, "0.1.0", 3);
    rejected(
        apply(&fixture, update_mode(&fixture, "0.2.0")),
        "channel rollback",
    );
    fs::remove_file(fixture.home.path.join("channels.json")).unwrap();
    rejected(
        apply(&fixture, update_mode(&fixture, "0.2.0")),
        "manager downgrade",
    );
    refresh(&mut fixture, "0.3.0", 4);
    fixture.publish(4, PAST, PAST, true);
    rejected(
        apply(&fixture, update_mode(&fixture, "0.2.0")),
        "TUF refresh rejected",
    );
    assert_eq!(contents(&fixture.home.path.join("bin")), before);
}

#[test]
fn remembered_manager_identity_rejects_republication_after_interrupted_publication() {
    let mut fixture = bootstrapped();
    let before = contents(&fixture.home.path.join("bin"));
    refresh(&mut fixture, "0.2.0", 2);
    assert!(
        lifecycle::run(
            &fixture.home,
            host(),
            update_mode(&fixture, "0.1.0"),
            fixture.source(),
            &|step| {
                if step == Step::Identity {
                    Err(Error::operational("interrupted"))
                } else {
                    Ok(())
                }
            }
        )
        .is_err()
    );
    assert_eq!(fixture.home.manager_identities().unwrap().len(), 2);
    manager_release(&mut fixture, "0.2.0", native("0.2.0", "exit"));
    fixture.publish(3, FUTURE, FUTURE, true);
    rejected(
        apply(&fixture, update_mode(&fixture, "0.1.0")),
        "republication",
    );
    assert_eq!(contents(&fixture.home.path.join("bin")), before);
}

#[derive(Clone, Debug)]
struct LateManagerFailure;
#[async_trait::async_trait]
impl Transport for LateManagerFailure {
    async fn fetch(&self, url: Url) -> std::result::Result<TransportStream, TransportError> {
        let stream = FilesystemTransport.fetch(url.clone()).await?;
        if url.path().ends_with("/qleisliup") {
            Ok(Box::pin(stream.chain(futures_util::stream::once(
                std::future::ready(Err(TransportError::new_with_cause(
                    tough::TransportErrorKind::Other,
                    url,
                    "late manager transport failure",
                ))),
            ))))
        } else {
            Ok(stream)
        }
    }
}

#[test]
fn late_manager_stream_errors_do_not_execute_or_publish_the_target() {
    let mut fixture = bootstrapped();
    let before = contents(&fixture.home.path.join("bin"));
    refresh(&mut fixture, "0.2.0", 2);
    let source = fixture.source();
    let source = Source {
        root: source.root,
        metadata: source.metadata,
        targets: source.targets,
        transport: LateManagerFailure,
        deadlines: source.deadlines,
    };
    rejected(
        lifecycle::run(
            &fixture.home,
            host(),
            update_mode(&fixture, "0.1.0"),
            source,
            &|_| Ok(()),
        ),
        "late manager transport failure",
    );
    assert_eq!(contents(&fixture.home.path.join("bin")), before);
    assert_eq!(fixture.home.manager_identities().unwrap().len(), 1);
}

#[test]
fn interrupted_manager_child() {
    let Some(base) = std::env::var_os("QLEISLIUP_UNIT_MANAGER_CRASH") else {
        return;
    };
    let base = PathBuf::from(base);
    let home = Home {
        path: base.join("home"),
    };
    let source = Source {
        root: fs::read(base.join("initial-root.json")).unwrap(),
        metadata: Url::from_directory_path(base.join("metadata")).unwrap(),
        targets: Url::from_directory_path(base.join("targets")).unwrap(),
        transport: FilesystemTransport,
        deadlines: distribution::Deadlines::default(),
    };
    lifecycle::run(
        &home,
        host(),
        Mode::Update {
            running: home.path.join("bin/qleisliup"),
            version: ExactVersion::parse("0.1.0").unwrap(),
        },
        source,
        &|step| {
            if step == Step::Identity {
                write(&base.join("manager-ready"), b"durable");
                loop {
                    std::thread::park();
                }
            }
            Ok(())
        },
    )
    .unwrap();
}

#[test]
fn killed_update_retains_old_manager_and_retries_with_persisted_identity() {
    let mut fixture = bootstrapped();
    let before = contents(&fixture.home.path.join("bin"));
    refresh(&mut fixture, "0.2.0", 2);
    let base = fixture.home.path.parent().unwrap();
    write(&base.join("initial-root.json"), &fixture.root);
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "install::tests::manager::interrupted_manager_child",
            "--nocapture",
        ])
        .env("QLEISLIUP_UNIT_MANAGER_CRASH", base)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while !base.join("manager-ready").exists() && std::time::Instant::now() < deadline {
        if let Some(status) = child.try_wait().unwrap() {
            panic!("manager child exited early: {status}");
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let ready = base.join("manager-ready").exists();
    child.kill().unwrap();
    child.wait().unwrap();
    assert!(ready, "manager child did not reach durable identity");
    // Private staging survives the kill; the following mutation must reclaim it.
    let abandoned: Vec<_> = fs::read_dir(fixture.home.path.join("bin"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| {
            p.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with(".qleisliup-manager-")
        })
        .collect();
    assert!(!abandoned.is_empty());
    assert_eq!(
        fs::read(manager_path(&fixture)).unwrap(),
        before["qleisliup"]
    );
    for proxy in PROXIES {
        assert_eq!(
            fs::read_link(fixture.home.path.join("bin").join(proxy)).unwrap(),
            Path::new("qleisliup")
        );
    }
    assert_eq!(fixture.home.manager_identities().unwrap().len(), 2);
    apply(&fixture, update_mode(&fixture, "0.1.0")).unwrap();
    assert!(abandoned.iter().all(|path| !path.exists()));
    assert_eq!(
        fs::read(manager_path(&fixture)).unwrap(),
        native("0.2.0", "valid")
    );
}

#[test]
fn concurrent_updates_publish_once_and_reject_a_stale_running_version() {
    let mut fixture = bootstrapped();
    refresh(&mut fixture, "0.2.0", 2);
    let barrier = Arc::new(std::sync::Barrier::new(2));
    let mut children = Vec::new();
    for _ in 0..2 {
        let home = fixture.home.clone();
        let source = fixture.source();
        let mode = update_mode(&fixture, "0.1.0");
        let barrier = barrier.clone();
        children.push(std::thread::spawn(move || {
            barrier.wait();
            lifecycle::run(&home, host(), mode, source, &|_| Ok(()))
        }));
    }
    let results: Vec<_> = children
        .into_iter()
        .map(|child| child.join().unwrap())
        .collect();
    assert_eq!(results.iter().filter(|result| result.is_ok()).count(), 1);
    assert_eq!(
        fs::read(manager_path(&fixture)).unwrap(),
        native("0.2.0", "valid")
    );
    assert_eq!(fixture.home.manager_identities().unwrap().len(), 2);
    apply(&fixture, update_mode(&fixture, "0.2.0")).unwrap();
}

#[test]
fn failure_after_rename_reports_publication_and_needs_no_version_pointer_repair() {
    let mut fixture = bootstrapped();
    refresh(&mut fixture, "0.2.0", 2);
    rejected(
        lifecycle::run(
            &fixture.home,
            host(),
            update_mode(&fixture, "0.1.0"),
            fixture.source(),
            &|step| {
                if step == Step::Published {
                    Err(Error::operational("injected completion failure"))
                } else {
                    Ok(())
                }
            },
        ),
        "manager 0.2.0 was published",
    );
    assert_eq!(
        fs::read(manager_path(&fixture)).unwrap(),
        native("0.2.0", "valid")
    );
    apply(&fixture, update_mode(&fixture, "0.2.0")).unwrap();
}

// Use an independently verified upstream binary inventory and an actual manager
// candidate. The enclosing TUF repository is still the isolated test fixture.
#[test]
#[ignore = "requires verified v0.3.1 binaries and a built v0.1.8 manager"]
fn qualify_published_pair_with_manager_candidate() {
    let input = |name| PathBuf::from(std::env::var_os(name).expect(name));
    let bin = input("QLEISLIUP_QUALIFY_BIN");
    let manager = input("QLEISLIUP_QUALIFY_MANAGER");
    let compiler_commit = std::env::var("QLEISLIUP_QUALIFY_QLEISLI_COMMIT").unwrap();
    let mut fixture = Fixture::new();
    let host = host();
    let version = "0.3.1";
    let root = format!("{version}-{host}");
    let manifest = json!({
        "schema": 3,
        "qleisli": version,
        "std": version,
        "std_kind": "embedded",
        "qlirgo": version,
        "qlirgo_checker_qleisli": version,
        "verifier": {"kind": "qleisli-kernel", "path": "bin/qleisli-kernel"},
        "compiler_commit": compiler_commit,
        "verifier_commit": compiler_commit,
        "host": host,
    });
    let mut archive = tar::Builder::new(Vec::new());
    append(
        &mut archive,
        &format!("{root}/toolchain.json"),
        &serde_json::to_vec(&manifest).unwrap(),
        0o644,
        tar::EntryType::Regular,
    );
    for tool in [
        "qleisli",
        "qleisli-kernel",
        "qlirgo",
        "qlilint",
        "qlifmt",
        "qlidoc",
    ] {
        append(
            &mut archive,
            &format!("{root}/bin/{tool}"),
            &fs::read(bin.join(tool)).unwrap(),
            0o755,
            tar::EntryType::Regular,
        );
    }
    for name in ["LICENSE", "NOTICE"] {
        append(
            &mut archive,
            &format!("{root}/{name}"),
            b"test archive only",
            0o644,
            tar::EntryType::Regular,
        );
    }
    let archive = zstd::stream::encode_all(archive.into_inner().unwrap().as_slice(), 1).unwrap();
    fixture.add_bundle(version, host, manifest, archive);
    refresh(&mut fixture, "0.1.6", 2);
    apply(&fixture, Mode::Bootstrap).unwrap();
    let marker = rewrite_as_schema_2_layout(&fixture);
    let version = ExactVersion::parse(version).unwrap();
    let selector = Selector::Release(version.clone());
    run(
        &fixture.home,
        &selector,
        host,
        fixture.source(),
        &|_| Ok(()),
    )
    .unwrap();
    crate::selection::set_default(&fixture.home, &version, host).unwrap();

    let candidate = env!("CARGO_PKG_VERSION");
    manager_release(&mut fixture, candidate, fs::read(manager).unwrap());
    fixture.publish(3, FUTURE, FUTURE, true);
    assert_eq!(
        apply(&fixture, update_mode(&fixture, "0.1.6"))
            .unwrap()
            .to_string(),
        candidate
    );
    let requests = fixture.requests.load(Ordering::Relaxed);
    let root = fixture.home.path.join("toolchains").join(root);
    // The update started from the layout that 0.1.6 published, so `qlilint` has
    // no link. The update reports it and migrates nothing, and the candidate
    // resolves the installed tool all the same.
    let managed = fixture.home.path.join("bin");
    assert_eq!(
        lifecycle::missing_proxy_notice(&fixture.home),
        missing(&fixture, "qlilint")
    );
    assert!(fs::symlink_metadata(managed.join("qlilint")).is_err());
    assert_eq!(
        fs::read(managed.join(".qleisliup-managed.json")).unwrap(),
        marker
    );
    let which = Command::new(manager_path(&fixture))
        .args(["which", "qlilint"])
        .current_dir(&fixture.home.path)
        .env("QLEISLIUP_HOME", &fixture.home.path)
        .env_remove("QLEISLIUP_TOOLCHAIN")
        .output()
        .unwrap();
    assert!(which.status.success());
    assert_eq!(
        which.stdout,
        format!("{}\n", root.join("bin/qlilint").display()).into_bytes()
    );
    // The documented recovery: one relative link, added by hand.
    symlink("qleisliup", managed.join("qlilint")).unwrap();
    assert_eq!(lifecycle::missing_proxy_notice(&fixture.home), None);
    let project = fixture.home.path.join("qualification-project");
    write(
        &project.join("Qlirgo.toml"),
        br#"schema-version = 2
[qrate]
name = "smoke"
version = "0.1.0"
edition = "2026"
[source]
root = "src"
[tests]
root = "tests"
[docs]
root = "docs"
"#,
    );
    write(
        &project.join("src/smoke.qli"),
        b"pub unitary fn identity(q: Q<Bit>) -> Q<Bit> { q }\n",
    );
    fs::create_dir(project.join("tests")).unwrap();
    fs::create_dir(project.join("docs")).unwrap();
    let guard = Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/without_developer_tools.sh");
    let run_tool = |path: &Path, args: &[&str], kernel: Option<&Path>| {
        let mut command = Command::new("sh");
        command
            .arg(&guard)
            .arg(path)
            .args(args)
            .current_dir(&project)
            .env("QLEISLIUP_HOME", &fixture.home.path)
            .env_remove("QLEISLIUP_TOOLCHAIN")
            .env_remove("QLEISLIUP_DEFAULT_KERNEL")
            .env_remove("QLEISLI_KERNEL");
        if let Some(kernel) = kernel {
            command.env("QLEISLI_KERNEL", kernel);
        }
        let output = command.output().unwrap();
        assert!(
            output.status.success(),
            "{path:?} {args:?}: {}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr),
        );
        output.stdout
    };
    for (tool, args) in [
        ("qleisli", &["check", ".", "--format=json"][..]),
        ("qlirgo", &["check", "--format=json"]),
        ("qlirgo", &["lint", "--format=json"]),
        ("qlilint", &["src", "--format=json"]),
    ] {
        let direct = run_tool(
            &root.join("bin").join(tool),
            args,
            Some(&root.join("bin/qleisli-kernel")),
        );
        let proxied = run_tool(&fixture.home.path.join("bin").join(tool), args, None);
        assert_eq!(
            serde_json::from_slice::<Value>(&direct).unwrap(),
            serde_json::from_slice::<Value>(&proxied).unwrap()
        );
    }
    assert_eq!(fixture.requests.load(Ordering::Relaxed), requests);
}

#[test]
fn candidates_that_change_during_the_probe_or_write_diagnostics_are_rejected() {
    for (behavior, diagnostic) in [
        ("rewrite", "changed after authentication"),
        ("stderr", "failed or reported"),
    ] {
        let mut fixture = bootstrapped();
        let before = contents(&fixture.home.path.join("bin"));
        manager_release(&mut fixture, "0.2.0", native("0.2.0", behavior));
        fixture.publish(2, FUTURE, FUTURE, true);
        rejected(apply(&fixture, update_mode(&fixture, "0.1.0")), diagnostic);
        assert_eq!(contents(&fixture.home.path.join("bin")), before);
        assert_eq!(fixture.home.manager_identities().unwrap().len(), 1);

        let mut fixture = Fixture::new();
        manager_release(&mut fixture, "0.1.0", native("0.1.0", behavior));
        fixture.publish(1, FUTURE, FUTURE, true);
        rejected(apply(&fixture, Mode::Bootstrap), diagnostic);
        assert!(!fixture.home.path.join("bin").exists());
        assert!(fixture.home.manager_identities().unwrap().is_empty());
    }
}

#[test]
fn bootstrap_refuses_an_empty_or_symlinked_bin_destination() {
    for case in 0..3 {
        let mut fixture = Fixture::new();
        refresh(&mut fixture, "0.1.0", 1);
        files::create_home(&fixture.home.path).unwrap();
        let bin = fixture.home.path.join("bin");
        let elsewhere = fixture._temp.path().join("elsewhere");
        fs::create_dir(&elsewhere).unwrap();
        match case {
            0 => fs::create_dir(&bin).unwrap(),
            1 => symlink(&elsewhere, &bin).unwrap(),
            _ => symlink("missing", &bin).unwrap(),
        }
        rejected(apply(&fixture, Mode::Bootstrap), "absent bin destination");
        assert_eq!(fixture.requests.load(Ordering::Relaxed), 0);
        assert_eq!(fs::read_dir(&elsewhere).unwrap().count(), 0);
        assert!(!fixture.home.path.join("missing").exists());
        let kind = fs::symlink_metadata(&bin).unwrap().file_type();
        if case == 0 {
            assert!(kind.is_dir());
            assert_eq!(fs::read_dir(&bin).unwrap().count(), 0);
        } else {
            assert!(kind.is_symlink());
        }
    }
}

#[test]
fn a_managed_executable_with_privileged_mode_bits_cannot_self_update() {
    use std::os::unix::fs::PermissionsExt;
    let mut exercised = 0;
    for mode in [0o4755, 0o2755, 0o1755] {
        let fixture = bootstrapped();
        let path = manager_path(&fixture);
        // A host may refuse a bit or silently clear it for an unprivileged owner.
        if fs::set_permissions(&path, fs::Permissions::from_mode(mode)).is_err()
            || fs::metadata(&path).unwrap().permissions().mode() & 0o7000 == 0
        {
            continue;
        }
        exercised += 1;
        let requests = fixture.requests.load(Ordering::Relaxed);
        rejected(
            apply(&fixture, update_mode(&fixture, "0.1.0")),
            "no privileged permission bits",
        );
        assert_eq!(fixture.requests.load(Ordering::Relaxed), requests);
    }
    assert!(exercised > 0, "no privileged mode bit could be set here");
}

// Each record is signed by the delegated manager role, so only its content is
// hostile. One bootstrapped home serves every case: a rejection changes nothing.
#[test]
fn hostile_signed_manager_manifests_and_channels_never_replace_the_manager() {
    let mut fixture = bootstrapped();
    let before = contents(&fixture.home.path.join("bin"));
    let other = crate::identity::HOSTS
        .iter()
        .copied()
        .find(|name| *name != host())
        .unwrap();
    for case in 0..15_u64 {
        manager_release(&mut fixture, "0.2.0", native("0.2.0", "valid"));
        let name = if case < 11 {
            "qleisliup/0.2.0/manifest.json"
        } else {
            "channels/qleisliup-stable.json"
        };
        let mut record: Value = serde_json::from_slice(&fixture.contents[name]).unwrap();
        match case {
            0 => record["schema"] = json!(2),
            1 => record["unexpected"] = json!(true),
            2 => record["qleisliup"] = json!("0.2.0+build"),
            3 => record["artifacts"][host()]["size"] = json!(0),
            4 => record["artifacts"][host()]["sha256"] = json!("F".repeat(64)),
            5 => record["artifacts"][host()]["extra"] = json!(1),
            6 => {
                record["artifacts"][host()]["target"] =
                    json!(format!("qleisliup/0.2.0/{other}/../{}/qleisliup", host()));
            }
            // Another host's path, an unknown host, and this host's artifact
            // offered only under another host's name.
            7 => {
                record["artifacts"][host()]["target"] =
                    json!(format!("qleisliup/0.2.0/{other}/qleisliup"));
            }
            8 => record["artifacts"]["unknown-host"] = record["artifacts"][host()].clone(),
            9 => {
                let artifacts = record["artifacts"].as_object_mut().unwrap();
                let artifact = artifacts.remove(host()).unwrap();
                artifacts.insert(other.to_owned(), artifact);
            }
            10 => record["artifacts"] = json!([]),
            11 => record["qleisliup"] = json!("0.2.0-rc.1"),
            12 => record["qleisliup"] = json!("v0.2.0"),
            13 => record["schema"] = json!(2),
            14 => record["unexpected"] = json!(true),
            _ => unreachable!(),
        }
        fixture
            .contents
            .insert(name.into(), serde_json::to_vec(&record).unwrap());
        fixture.publish(2 + case, FUTURE, FUTURE, true);
        assert!(
            apply(&fixture, update_mode(&fixture, "0.1.0")).is_err(),
            "accepted case {case}"
        );
        assert_eq!(contents(&fixture.home.path.join("bin")), before);
        assert_eq!(fixture.home.manager_identities().unwrap().len(), 1);
    }
    // The honest release is still accepted afterwards.
    refresh(&mut fixture, "0.2.0", 100);
    let updated = apply(&fixture, update_mode(&fixture, "0.1.0")).unwrap();
    assert_eq!(updated.to_string(), "0.2.0");
}
