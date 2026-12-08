use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::error::{Error, Result};
use crate::files;
use crate::identity::ExactVersion;
use crate::state::Home;

pub(crate) const NAME: &str = "qleisli-toolchain.toml";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Declaration {
    toolchain: Toolchain,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Toolchain {
    version: String,
}

pub(crate) fn parse(bytes: &[u8], path: &Path) -> Result<ExactVersion> {
    let text = std::str::from_utf8(bytes).map_err(|error| Error::file(path, error))?;
    let declaration: Declaration = toml::from_str(text)
        .map_err(|error| Error::file(path, format!("invalid toolchain declaration: {error}")))?;
    ExactVersion::parse(&declaration.toolchain.version).map_err(|error| Error::file(path, error))
}

pub(crate) fn nearest(cwd: &Path) -> Result<Option<(ExactVersion, PathBuf)>> {
    let cwd = cwd
        .canonicalize()
        .map_err(|error| Error::file(cwd, error))?;
    for parent in cwd.ancestors() {
        let path = parent.join(NAME);
        if let Some(bytes) = files::read_optional(&path)? {
            return Ok(Some((parse(&bytes, &path)?, path)));
        }
    }
    Ok(None)
}

pub(crate) fn pin(home: &Home, cwd: &Path, version: &ExactVersion) -> Result<PathBuf> {
    let cwd = cwd
        .canonicalize()
        .map_err(|error| Error::file(cwd, error))?;
    let path = cwd.join(NAME);
    validate_existing(&path)?;
    let _home_lock = home.lock()?;
    // Directory locking also serializes pin writers using different manager homes.
    let _directory_lock = files::Lock::directory(&cwd)?;
    validate_existing(&path)?;
    let bytes = format!("[toolchain]\nversion = \"{version}\"\n");
    files::replace(&cwd, NAME, bytes.as_bytes(), 0o644)?;
    Ok(path)
}

fn validate_existing(path: &Path) -> Result<()> {
    if let Some(bytes) = files::read_optional(path)? {
        parse(&bytes, path)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mutation::Mutator;

    const VALID: &str = "[toolchain]\nversion = \"0.4.0\"\n";

    fn parsed(text: impl AsRef<[u8]>) -> Result<ExactVersion> {
        parse(text.as_ref(), Path::new(NAME))
    }

    // A declaration is read from every ancestor of the working directory, so
    // its bytes are chosen by whoever supplies the repository.
    #[test]
    fn hostile_declarations_fail_without_exhausting_the_process() {
        const SIZE: usize = 1024 * 1024;
        let cases: Vec<(&str, Vec<u8>)> = vec![
            ("nested tables", b"[".repeat(SIZE)),
            (
                "nested arrays",
                format!("a = {}", "[".repeat(SIZE - 4)).into_bytes(),
            ),
            (
                "nested inline tables",
                format!("a = {}", "{ b = ".repeat(SIZE / 6)).into_bytes(),
            ),
            (
                "deep dotted key",
                format!("{}x = 1", "a.".repeat(SIZE / 2 - 4)).into_bytes(),
            ),
            (
                "long version",
                format!("[toolchain]\nversion = \"{}\"\n", "9".repeat(SIZE - 32)).into_bytes(),
            ),
            (
                "many keys",
                format!("[toolchain]\n{}", "k = 1\n".repeat(SIZE / 6)).into_bytes(),
            ),
            (
                "repeated key",
                format!("{VALID}version = \"0.5.0\"\n").into_bytes(),
            ),
            ("repeated table", format!("{VALID}{VALID}").into_bytes()),
            (
                "unknown key",
                format!("{VALID}path = \"/opt/other\"\n").into_bytes(),
            ),
            (
                "unknown table",
                format!("{VALID}[tools]\nqleisli = \"/opt/other\"\n").into_bytes(),
            ),
            ("NUL", b"[toolchain]\nversion = \"0.4.0\0\"\n".to_vec()),
            (
                "invalid UTF-8",
                b"[toolchain]\nversion = \"0.4.0\xff\"\n".to_vec(),
            ),
            ("empty", Vec::new()),
        ];
        for (case, bytes) in cases {
            assert!(parsed(bytes).is_err(), "accepted {case}");
        }
        for value in [
            "1",
            "0.4",
            "true",
            "[\"0.4.0\"]",
            "{ exact = \"0.4.0\" }",
            "2026-12-08",
            "\"stable\"",
            "\"^0.4\"",
            "\" 0.4.0\"",
            "\"0.4.0\\n\"",
            "\"dev\"",
            "\"../0.4.0\"",
            "\"\"",
        ] {
            assert!(
                parsed(format!("[toolchain]\nversion = {value}\n")).is_err(),
                "accepted version = {value}"
            );
        }
        // Equivalent spellings and a large comment remain one exact version.
        for text in [
            VALID.to_owned(),
            "toolchain.version = '0.4.0'".to_owned(),
            "toolchain = { version = \"0.4.0\" }".to_owned(),
            format!("{VALID}#{}\n", "#".repeat(SIZE - 64)),
        ] {
            assert_eq!(parsed(&text).unwrap().to_string(), "0.4.0");
        }
    }

    #[test]
    fn mutated_declarations_yield_an_error_or_one_canonical_exact_version() {
        let mut generator = Mutator::new(0x5eed_dec1);
        let mut accepted = 0;
        for _ in 0..50_000 {
            let bytes = generator.mutated(VALID.as_bytes(), 4);
            if let Ok(version) = parsed(&bytes) {
                accepted += 1;
                let text = version.to_string();
                assert_eq!(ExactVersion::parse(&text).unwrap(), version);
                assert!(
                    text.bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || b".-+".contains(&byte)),
                    "{text:?}"
                );
            }
        }
        assert!(accepted > 0);
    }
}
