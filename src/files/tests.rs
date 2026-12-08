use super::*;
use std::os::unix::fs::{FileTypeExt, PermissionsExt, symlink};
use std::process::{Command, Stdio};

#[test]
fn existing_managed_directories_reject_shared_write_permissions_without_chmod() {
    let temporary = tempfile::tempdir().unwrap();
    let home = temporary.path().join("home");
    fs::create_dir(&home).unwrap();
    for mode in [0o770, 0o707, 0o777, 0o1777] {
        fs::set_permissions(&home, fs::Permissions::from_mode(mode)).unwrap();
        assert!(create_home(&home).is_err());
        assert!(create_directory(&home).is_err());
        assert!(Lock::home(&home).is_err());
        assert!(!home.join(".mutation-lock").exists());
        assert_eq!(
            fs::metadata(&home).unwrap().permissions().mode() & 0o7777,
            mode
        );
    }
    for mode in [0o700, 0o750, 0o755] {
        fs::set_permissions(&home, fs::Permissions::from_mode(mode)).unwrap();
        create_home(&home).unwrap();
        create_directory(&home).unwrap();
    }
}

#[test]
fn state_write_reclaims_only_reserved_files_in_bounded_batches() {
    let temporary = tempfile::tempdir().unwrap();
    let path = temporary.path();
    let _lock = Lock::directory(path).unwrap();
    let untouched = [
        ".qleisliup-state-short.tmp",
        ".qleisliup-state-ABCDEFGHIJKLMNOP.tmp.backup",
        ".qleisliup-001-0.tmp",
        ".qleisliup-0-0.tmp",
        ".qleisliup-1-not-a-counter.tmp",
        "current.json",
        "identities.json",
        "links.json",
        "qleisli-toolchain.toml",
    ];
    for name in untouched {
        fs::write(path.join(name), b"preserved").unwrap();
    }
    for counter in 0..40 {
        fs::write(
            path.join(format!(".qleisliup-123-{counter}.tmp")),
            b"abandoned",
        )
        .unwrap();
    }
    let random = path.join(".qleisliup-state-ABCDEFGHIJKLMNOP.tmp");
    fs::write(&random, b"abandoned").unwrap();
    replace(path, "settings.json", b"new", 0o600).unwrap();
    let stale_count = || {
        fs::read_dir(path)
            .unwrap()
            .filter(|e| state_temporary(e.as_ref().unwrap().file_name().as_encoded_bytes()))
            .count()
    };
    assert_eq!(stale_count(), 9);
    replace(path, "settings.json", b"newer", 0o600).unwrap();
    assert_eq!(stale_count(), 0);
    for name in untouched {
        assert_eq!(fs::read(path.join(name)).unwrap(), b"preserved");
    }
    assert_eq!(fs::read(path.join("settings.json")).unwrap(), b"newer");
}

#[test]
fn state_temporary_cleanup_rejects_links_and_special_entries() {
    let temporary = tempfile::tempdir().unwrap();
    let outside = temporary.path().join("outside");
    fs::write(&outside, b"outside").unwrap();
    let path = temporary.path().join("project");
    fs::create_dir(&path).unwrap();
    let _lock = Lock::directory(&path).unwrap();
    let destination = path.join("qleisli-toolchain.toml");
    fs::write(&destination, b"committed").unwrap();
    let stale = path.join(".qleisliup-1-0.tmp");
    symlink(&outside, &stale).unwrap();
    assert!(replace(&path, "qleisli-toolchain.toml", b"new", 0o644).is_err());
    assert_eq!(fs::read(&outside).unwrap(), b"outside");
    assert_eq!(fs::read(&destination).unwrap(), b"committed");
    assert!(stale.is_symlink());
    fs::remove_file(&stale).unwrap();
    fs::create_dir(&stale).unwrap();
    assert!(replace(&path, "qleisli-toolchain.toml", b"new", 0o644).is_err());
    assert!(stale.is_dir());
}

#[test]
fn state_temporary_scan_limit_preserves_committed_state() {
    let temporary = tempfile::tempdir().unwrap();
    let path = temporary.path();
    let _lock = Lock::directory(path).unwrap();
    fs::write(path.join("settings.json"), b"committed").unwrap();
    fs::write(path.join(".qleisliup-1-0.tmp"), b"stale").unwrap();
    for i in 0..4096 {
        fs::write(path.join(format!("unrelated-{i}")), b"").unwrap();
    }
    assert!(replace(path, "settings.json", b"new", 0o600).is_err());
    assert_eq!(fs::read(path.join("settings.json")).unwrap(), b"committed");
    assert_eq!(fs::read(path.join(".qleisliup-1-0.tmp")).unwrap(), b"stale");
}

#[test]
fn interrupted_state_write_child() {
    let Some(path) = std::env::var_os("QLEISLIUP_UNIT_STATE_CRASH") else {
        return;
    };
    let path = std::path::PathBuf::from(path);
    let _lock = Lock::directory(&path).unwrap();
    replace_with(&path, "settings.json", b"uncommitted", 0o600, true, || {
        fs::write(path.join("ready"), b"ready").unwrap();
        loop {
            std::thread::park();
        }
    })
    .unwrap();
}

#[test]
fn killed_state_writer_keeps_committed_state_and_restart_reclaims_temporary() {
    let temporary = tempfile::tempdir().unwrap();
    let path = temporary.path();
    fs::write(path.join("settings.json"), b"committed").unwrap();
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "files::tests::interrupted_state_write_child",
            "--nocapture",
        ])
        .env("QLEISLIUP_UNIT_STATE_CRASH", path)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while !path.join("ready").exists() && std::time::Instant::now() < deadline {
        if let Some(status) = child.try_wait().unwrap() {
            panic!("state writer exited early: {status}");
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let ready = path.join("ready").exists();
    child.kill().unwrap();
    child.wait().unwrap();
    assert!(ready, "state writer never reached the rename boundary");
    let abandoned: Vec<_> = fs::read_dir(path)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| state_temporary(p.file_name().unwrap().as_encoded_bytes()))
        .collect();
    assert_eq!(abandoned.len(), 1);
    assert_eq!(fs::read(path.join("settings.json")).unwrap(), b"committed");
    let _lock = Lock::directory(path).unwrap();
    replace(path, "settings.json", b"restarted", 0o600).unwrap();
    assert!(!abandoned[0].exists());
    assert_eq!(fs::read(path.join("settings.json")).unwrap(), b"restarted");
}

#[test]
fn project_pin_directory_can_be_shared_writable() {
    let temporary = tempfile::tempdir().unwrap();
    fs::set_permissions(temporary.path(), fs::Permissions::from_mode(0o770)).unwrap();
    let _lock = Lock::directory(temporary.path()).unwrap();
    replace(temporary.path(), "qleisli-toolchain.toml", b"pin", 0o644).unwrap();
}

fn fifo(path: &Path) {
    let status = Command::new("mkfifo").arg(path).status().unwrap();
    assert!(status.success(), "mkfifo failed for {}", path.display());
}

// A blocking open would hang the suite; turn that into a failure instead.
fn within<T: Send + 'static>(operation: impl FnOnce() -> T + Send + 'static) -> T {
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || sender.send(operation()));
    receiver
        .recv_timeout(std::time::Duration::from_secs(20))
        .expect("the operation blocked on a special file")
}

#[test]
fn the_mutation_lock_is_never_followed_and_must_be_a_regular_file() {
    let temporary = tempfile::tempdir().unwrap();
    let home = temporary.path().join("home");
    create_home(&home).unwrap();
    let outside = temporary.path().join("outside");
    fs::write(&outside, b"outside").unwrap();
    let lock = home.join(".mutation-lock");

    symlink(&outside, &lock).unwrap();
    assert!(Lock::home(&home).is_err());
    assert_eq!(fs::read(&outside).unwrap(), b"outside");
    fs::remove_file(&lock).unwrap();

    // A dangling link must not create its target either.
    let missing = temporary.path().join("missing");
    symlink(&missing, &lock).unwrap();
    assert!(Lock::home(&home).is_err());
    assert!(fs::symlink_metadata(&missing).is_err());
    fs::remove_file(&lock).unwrap();

    fifo(&lock);
    let path = home.clone();
    let error = within(move || Lock::home(&path).err().map(|error| error.to_string()))
        .expect("a FIFO was accepted as the mutation lock");
    assert!(error.contains("lock must be a regular file"), "{error}");
    assert!(fs::symlink_metadata(&lock).unwrap().file_type().is_fifo());
    fs::remove_file(&lock).unwrap();

    fs::create_dir(&lock).unwrap();
    assert!(Lock::home(&home).is_err());
    fs::remove_dir(&lock).unwrap();

    let _lock = Lock::home(&home).unwrap();
    let metadata = fs::symlink_metadata(&lock).unwrap();
    assert!(metadata.is_file());
    assert_eq!(metadata.permissions().mode() & 0o077, 0);
}

#[test]
fn bounded_reads_reject_links_and_special_files_without_blocking() {
    let temporary = tempfile::tempdir().unwrap();
    let root = temporary.path();
    let outside = root.join("outside");
    fs::write(&outside, b"outside").unwrap();
    let path = root.join("settings.json");
    assert_eq!(read_optional(&path).unwrap(), None);

    symlink(&outside, &path).unwrap();
    assert!(read_optional(&path).is_err());
    fs::remove_file(&path).unwrap();

    // A dangling link is an error, never an absent file.
    symlink(root.join("missing"), &path).unwrap();
    assert!(read_optional(&path).is_err());
    fs::remove_file(&path).unwrap();

    fifo(&path);
    let rejected = |path: &Path| {
        let path = path.to_owned();
        within(move || read_optional(&path).map_err(|error| error.to_string()))
            .expect_err("a special file was read as metadata")
    };
    assert!(rejected(&path).contains("expected a regular file"));
    // Bytes already waiting in the FIFO are not read as a record.
    let mut writer = File::options().read(true).write(true).open(&path).unwrap();
    writer.write_all(br#"{"schema":1}"#).unwrap();
    assert!(rejected(&path).contains("expected a regular file"));
    drop(writer);
    fs::remove_file(&path).unwrap();

    fs::create_dir(&path).unwrap();
    assert!(read_optional(&path).is_err());
    fs::remove_dir(&path).unwrap();

    let socket = root.join("socket");
    let _listener = std::os::unix::net::UnixListener::bind(&socket).unwrap();
    fs::rename(&socket, &path).unwrap();
    rejected(&path);
}

#[test]
fn state_replacement_refuses_special_destinations_and_leaves_no_temporary() {
    let temporary = tempfile::tempdir().unwrap();
    let path = temporary.path();
    let _lock = Lock::directory(path).unwrap();
    let destination = path.join("settings.json");
    let temporaries = || {
        fs::read_dir(path)
            .unwrap()
            .filter(|e| state_temporary(e.as_ref().unwrap().file_name().as_encoded_bytes()))
            .count()
    };

    fifo(&destination);
    let directory = path.to_owned();
    let error = within(move || {
        replace(&directory, "settings.json", b"new", 0o600).map_err(|error| error.to_string())
    })
    .expect_err("a FIFO destination was replaced");
    assert!(error.contains("refusing to replace"), "{error}");
    assert!(
        fs::symlink_metadata(&destination)
            .unwrap()
            .file_type()
            .is_fifo()
    );
    assert_eq!(temporaries(), 0);
    fs::remove_file(&destination).unwrap();

    fs::create_dir(&destination).unwrap();
    fs::write(destination.join("kept"), b"kept").unwrap();
    assert!(replace(path, "settings.json", b"new", 0o600).is_err());
    assert_eq!(fs::read(destination.join("kept")).unwrap(), b"kept");
    assert_eq!(temporaries(), 0);
}

#[test]
fn generated_names_are_exactly_a_prefix_and_six_ascii_alphanumerics() {
    let mut generator = crate::mutation::Mutator::new(0x5eed_9e4e);
    let mut accepted = 0;
    for _ in 0..50_000 {
        let name = generator.mutated(b"install-AbCd01", 2);
        let expected = name.len() == 14
            && name.starts_with(b"install-")
            && name[8..].iter().all(u8::is_ascii_alphanumeric);
        assert_eq!(generated_name(&name, b"install-"), expected, "{name:?}");
        accepted += usize::from(expected);
    }
    assert!(accepted > 0);
    for name in [
        &b"install-AbCd0"[..],
        b"install-AbCd012",
        b"install-AbCd0/",
        b"install-AbCd0.",
        b"install-AbCd0\xc3",
        b"Install-AbCd01",
        b"state-AbCd01",
        b"install-",
        b"",
    ] {
        assert!(!generated_name(name, b"install-"), "{name:?}");
    }
}

#[test]
fn managed_directories_must_be_owned_by_the_effective_user_or_root() {
    use std::os::unix::fs::MetadataExt;
    assert!(owner_trusted(501, 501) && owner_trusted(0, 501) && owner_trusted(0, 0));
    assert!(!owner_trusted(502, 501) && !owner_trusted(501, 0) && !owner_trusted(u32::MAX, 501));

    let temporary = tempfile::tempdir().unwrap();
    let home = temporary.path().join("home");
    create_home(&home).unwrap();
    let owner = fs::metadata(&home).unwrap().uid();
    let file = open_directory(&home).unwrap();
    check_owned_directory(&file, &home, owner).unwrap();
    // Every directory is acceptable to root's own tests; skip the foreign cases there.
    if owner != 0 {
        // Another unprivileged user, and root itself, must not trust this directory.
        for effective in [owner.wrapping_add(1), 0] {
            let error = check_owned_directory(&file, &home, effective)
                .unwrap_err()
                .to_string();
            assert!(error.contains("repair its ownership"), "{error}");
            assert!(error.contains(&format!("user ID {owner},")), "{error}");
        }
    }
    // Correct ownership does not excuse shared write permission.
    fs::set_permissions(&home, fs::Permissions::from_mode(0o770)).unwrap();
    let error = check_owned_directory(&file, &home, owner)
        .unwrap_err()
        .to_string();
    assert!(error.contains("repair its permissions"), "{error}");
    fs::set_permissions(&home, fs::Permissions::from_mode(0o700)).unwrap();

    // The process-level check applies the effective user, and accepts a
    // directory that root owns and others cannot write.
    managed_directory(&home).unwrap();
    let system = Path::new("/usr");
    let metadata = fs::symlink_metadata(system).unwrap();
    assert!(metadata.is_dir() && metadata.uid() == 0);
    assert_eq!(metadata.permissions().mode() & 0o022, 0);
    managed_directory(system).unwrap();
}
