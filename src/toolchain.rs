use std::path::{Path, PathBuf};

use serde::{Deserialize, Deserializer, Serialize};

use crate::error::{Error, Result};
use crate::files;
use crate::identity::ExactVersion;
use crate::state::{
    ArtifactIdentity, Home, IdentityKind, Ledger, read_json, relative_path, required_json,
};

pub(crate) const LEGACY_PROXIES: [&str; 6] =
    ["qli", "qleisli", "qargo", "qlippy", "qlifmt", "qlidoc"];
pub(crate) const QLIRGO_PROXIES: [&str; 2] = ["qlirgo", "qlinties"];
pub(crate) const QLILINT_PROXY: &str = "qlilint";
const LEGACY_TOOLS: [&str; 5] = ["qleisli", "qargo", "qlippy", "qlifmt", "qlidoc"];
const QLIRGO_TOOLS: [&str; 5] = ["qleisli", "qlirgo", "qlinties", "qlifmt", "qlidoc"];
const QLILINT_TOOLS: [&str; 5] = ["qleisli", "qlirgo", QLILINT_PROXY, "qlifmt", "qlidoc"];
pub(crate) const RECEIPT: &str = ".qleisliup-receipt.json";

pub(crate) fn proxy_name(name: &str) -> bool {
    LEGACY_PROXIES.contains(&name) || QLIRGO_PROXIES.contains(&name) || name == QLILINT_PROXY
}

// A missing member can belong to the other schema. An explicit null is invalid.
pub(crate) fn present_string<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<Option<String>, D::Error> {
    String::deserialize(deserializer).map(Some)
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(tag = "kind", deny_unknown_fields)]
pub(crate) enum Verifier {
    #[serde(rename = "embedded-rust")]
    EmbeddedRust,
    #[serde(rename = "external")]
    External { protocol: u32, path: String },
    #[serde(rename = "qleisli-kernel")]
    QleisliKernel { path: String },
}

impl Verifier {
    fn path(&self) -> Option<&str> {
        match self {
            Self::EmbeddedRust => None,
            Self::External { path, .. } | Self::QleisliKernel { path } => Some(path),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum StdKind {
    Embedded,
    Directory,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Manifest {
    pub(crate) schema: u32,
    pub(crate) qleisli: String,
    pub(crate) std: String,
    pub(crate) std_kind: StdKind,
    #[serde(default, deserialize_with = "present_string")]
    pub(crate) qargo: Option<String>,
    #[serde(default, deserialize_with = "present_string")]
    pub(crate) qargo_checker_qleisli: Option<String>,
    #[serde(default, deserialize_with = "present_string")]
    pub(crate) qlirgo: Option<String>,
    #[serde(default, deserialize_with = "present_string")]
    pub(crate) qlirgo_checker_qleisli: Option<String>,
    pub(crate) verifier: Verifier,
    pub(crate) compiler_commit: String,
    pub(crate) verifier_commit: String,
    pub(crate) host: String,
}

impl Manifest {
    pub(crate) fn suite(&self) -> Result<(&'static str, &str, &str)> {
        match (
            self.schema,
            self.qargo.as_deref(),
            self.qargo_checker_qleisli.as_deref(),
            self.qlirgo.as_deref(),
            self.qlirgo_checker_qleisli.as_deref(),
        ) {
            (1, Some(version), Some(checker), None, None) => Ok(("qargo", version, checker)),
            (2 | 3, None, None, Some(version), Some(checker)) => Ok(("qlirgo", version, checker)),
            (1..=3, ..) => Err(Error::operational(
                "tool suite fields do not match the manifest schema",
            )),
            _ => Err(Error::operational(format!(
                "unsupported schema {}",
                self.schema
            ))),
        }
    }

    fn inventory(&self) -> &[&str] {
        match self.schema {
            2 => &QLIRGO_TOOLS,
            3 => &QLILINT_TOOLS,
            _ => &LEGACY_TOOLS,
        }
    }

    pub(crate) fn validate(&self, path: &Path, host: &str) -> Result<()> {
        let (_, version, checker) = self.suite().map_err(|error| Error::file(path, error))?;
        for value in [&*self.qleisli, &*self.std, version, checker] {
            ExactVersion::parse(value).map_err(|error| Error::file(path, error))?;
        }
        if self.qleisli != self.std || self.host != host {
            return Err(Error::file(path, "Qleisli/std version or host mismatch"));
        }
        for commit in [&self.compiler_commit, &self.verifier_commit] {
            if !matches!(commit.len(), 40 | 64)
                || !commit.bytes().all(|byte| byte.is_ascii_hexdigit())
            {
                return Err(Error::file(
                    path,
                    "expected full compiler/verifier commit IDs",
                ));
            }
        }
        if matches!(self.verifier, Verifier::QleisliKernel { .. }) != matches!(self.schema, 2 | 3) {
            return Err(Error::file(
                path,
                "verifier kind does not match the manifest schema",
            ));
        }
        if matches!(self.verifier, Verifier::External { protocol: 0, .. }) {
            return Err(Error::file(
                path,
                "external verifier protocol must be positive",
            ));
        }
        if let Some(external) = self.verifier.path() {
            relative_path(external).map_err(|error| Error::file(path, error))?;
        }
        Ok(())
    }

    pub(crate) fn write_receipt(&self, root: &Path, identity: &ArtifactIdentity) -> Result<()> {
        let receipt = Receipt {
            schema: self.schema,
            qleisli: self.qleisli.clone(),
            std: self.std.clone(),
            std_kind: self.std_kind.clone(),
            qargo: self.qargo.clone(),
            qargo_checker_qleisli: self.qargo_checker_qleisli.clone(),
            qlirgo: self.qlirgo.clone(),
            qlirgo_checker_qleisli: self.qlirgo_checker_qleisli.clone(),
            host: self.host.clone(),
            verifier: self.verifier.clone(),
            manifest_target: identity.manifest_target.clone(),
            manifest_sha256: identity.manifest_sha256.clone(),
            artifact_target: identity.artifact_target.clone(),
            artifact_sha256: identity.artifact_sha256.clone(),
            artifact_size: identity.artifact_size,
            authenticated: true,
        };
        let bytes = serde_json::to_vec_pretty(&receipt)
            .map_err(|error| Error::operational(error.to_string()))?;
        files::replace_staged(root, RECEIPT, &bytes, 0o600)
    }
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Receipt {
    schema: u32,
    qleisli: String,
    std: String,
    std_kind: StdKind,
    #[serde(
        default,
        deserialize_with = "present_string",
        skip_serializing_if = "Option::is_none"
    )]
    qargo: Option<String>,
    #[serde(
        default,
        deserialize_with = "present_string",
        skip_serializing_if = "Option::is_none"
    )]
    qargo_checker_qleisli: Option<String>,
    #[serde(
        default,
        deserialize_with = "present_string",
        skip_serializing_if = "Option::is_none"
    )]
    qlirgo: Option<String>,
    #[serde(
        default,
        deserialize_with = "present_string",
        skip_serializing_if = "Option::is_none"
    )]
    qlirgo_checker_qleisli: Option<String>,
    host: String,
    verifier: Verifier,
    manifest_target: String,
    manifest_sha256: String,
    artifact_target: String,
    artifact_sha256: String,
    artifact_size: u64,
    authenticated: bool,
}

impl Receipt {
    fn identity(&self) -> ArtifactIdentity {
        ArtifactIdentity {
            manifest_target: self.manifest_target.clone(),
            manifest_sha256: self.manifest_sha256.clone(),
            artifact_target: self.artifact_target.clone(),
            artifact_sha256: self.artifact_sha256.clone(),
            artifact_size: self.artifact_size,
        }
    }
}

#[derive(Debug)]
pub(crate) struct Toolchain {
    pub(crate) name: String,
    pub(crate) root: PathBuf,
    pub(crate) host: String,
    pub(crate) manifest: Option<Manifest>,
    pub(crate) linked: bool,
}

impl Toolchain {
    pub(crate) fn release(
        home: &Home,
        version: &ExactVersion,
        host: &str,
        ledger: &Ledger<'_>,
    ) -> Result<Self> {
        let name = format!("{version}-{host}");
        let root = home.path.join("toolchains").join(&name);
        files::managed_directory(&home.path.join("toolchains"))?;
        let remembered = ledger.get(IdentityKind::Release, version, host)?;
        Self::release_at(&root, version, host, remembered.as_ref())
    }

    pub(crate) fn release_at(
        root: &Path,
        version: &ExactVersion,
        host: &str,
        remembered: Option<&ArtifactIdentity>,
    ) -> Result<Self> {
        files::managed_directory(root)?;
        let manifest_path = root.join("toolchain.json");
        let manifest: Manifest = required_json(&manifest_path)?;
        manifest.validate(&manifest_path, host)?;
        if manifest.qleisli != version.to_string() {
            return Err(Error::file(
                &manifest_path,
                "manifest version differs from selected release",
            ));
        }
        let receipt_path = root.join(RECEIPT);
        let receipt: Receipt = required_json(&receipt_path)?;
        if !receipt.authenticated
            || receipt.schema != manifest.schema
            || receipt.qleisli != manifest.qleisli
            || receipt.std != manifest.std
            || receipt.std_kind != manifest.std_kind
            || receipt.qargo != manifest.qargo
            || receipt.qargo_checker_qleisli != manifest.qargo_checker_qleisli
            || receipt.qlirgo != manifest.qlirgo
            || receipt.qlirgo_checker_qleisli != manifest.qlirgo_checker_qleisli
            || receipt.host != manifest.host
            || receipt.verifier != manifest.verifier
        {
            return Err(Error::file(
                &receipt_path,
                "receipt does not match the release manifest and installation authentication record",
            ));
        }
        let identity = receipt.identity();
        identity
            .validate()
            .map_err(|error| Error::file(&receipt_path, error))?;
        identity
            .bind_release(version, host)
            .map_err(|error| Error::file(&receipt_path, error))?;
        if remembered != Some(&identity) {
            return Err(Error::file(
                &receipt_path,
                "receipt differs from the remembered release identity (or identity is missing)",
            ));
        }
        files::managed_directory(&root.join("bin"))?;
        for tool in manifest.inventory() {
            files::regular(&root.join("bin").join(tool), true)?;
        }
        for file in ["LICENSE", "NOTICE"] {
            files::regular(&root.join(file), false)?;
        }
        if manifest.std_kind == StdKind::Directory {
            files::managed_directory(&root.join("std"))?;
        }
        validate_external(root, &manifest, false)?;
        Ok(Self {
            name: version.to_string(),
            root: root
                .canonicalize()
                .map_err(|error| Error::file(root, error))?,
            host: host.to_owned(),
            manifest: Some(manifest),
            linked: false,
        })
    }

    pub(crate) fn linked(name: &str, root: &Path, host: &str) -> Result<Self> {
        files::directory(root).map_err(|error| {
            Error::operational(format!(
                "linked toolchain {name:?} is unavailable; repair its directory: {error}"
            ))
        })?;
        let canonical = root
            .canonicalize()
            .map_err(|error| Error::file(root, error))?;
        if canonical != root {
            return Err(Error::file(
                root,
                "linked path is not canonical; repair the registration",
            ));
        }
        files::directory(&root.join("bin"))?;
        files::regular(&root.join("bin/qleisli"), true)?;
        files::not_manager(&root.join("bin/qleisli"))?;
        let manifest_path = root.join("toolchain.json");
        let manifest: Option<Manifest> = read_json(&manifest_path)?;
        if let Some(manifest) = &manifest {
            manifest.validate(&manifest_path, host)?;
            if manifest.std_kind == StdKind::Directory {
                files::directory(&root.join("std"))?;
            }
            validate_external(root, manifest, true)?;
        }
        Ok(Self {
            name: name.to_owned(),
            root: canonical,
            host: host.to_owned(),
            manifest,
            linked: true,
        })
    }

    pub(crate) fn executable(&self, tool: &str) -> Result<PathBuf> {
        let tool = if tool == "qli" { "qleisli" } else { tool };
        if !proxy_name(tool) {
            return Err(Error::usage(format!("unknown tool {tool:?}")));
        }
        if !self.linked
            && self
                .manifest
                .as_ref()
                .is_some_and(|manifest| !manifest.inventory().contains(&tool))
        {
            return Err(Error::operational(format!(
                "selected release does not provide {tool}"
            )));
        }
        let path = self.root.join("bin").join(tool);
        if self.linked {
            files::directory(&self.root.join("bin"))?;
        } else {
            files::managed_directory(&self.root.join("bin"))?;
        }
        files::regular(&path, true)?;
        files::not_manager(&path)?;
        path.canonicalize()
            .map_err(|error| Error::file(&path, error))
    }

    pub(crate) fn native_kernel(&self) -> Option<PathBuf> {
        match &self.manifest.as_ref()?.verifier {
            Verifier::QleisliKernel { path } => Some(self.root.join(path)),
            _ => None,
        }
    }
}

fn validate_external(root: &Path, manifest: &Manifest, linked: bool) -> Result<()> {
    if let Some(path) = manifest.verifier.path() {
        let relative = relative_path(path)?;
        let mut parent = root.to_path_buf();
        if let Some(directories) = relative.parent() {
            for component in directories.components() {
                parent.push(component);
                if linked {
                    files::directory(&parent)?;
                } else {
                    files::managed_directory(&parent)?;
                }
            }
        }
        let executable = root.join(relative);
        files::regular(&executable, true)?;
        if matches!(manifest.verifier, Verifier::QleisliKernel { .. }) {
            files::not_manager(&executable)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity::HOSTS;
    use crate::mutation::Mutator;
    use std::os::unix::fs::PermissionsExt;

    // A linked manifest is local and unauthenticated, and is parsed on every
    // proxy dispatch through that link.
    #[test]
    fn mutated_linked_manifests_never_name_a_tool_outside_their_toolchain() {
        let temporary = tempfile::tempdir().unwrap();
        let root = temporary.path().canonicalize().unwrap().join("linked");
        for tool in ["bin/qleisli", "lib/verifier", "libexec/qleisli-kernel"] {
            let path = root.join(tool);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, "#!/bin/sh\n").unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        std::fs::create_dir(root.join("std")).unwrap();
        let host = HOSTS[0];
        let commits = format!(
            r#""compiler_commit":"{}","verifier_commit":"{}","host":"{host}""#,
            "a".repeat(40),
            "b".repeat(64)
        );
        let seeds = [
            format!(
                r#"{{"schema":1,"qleisli":"0.3.0","std":"0.3.0","std_kind":"embedded","qargo":"0.2.1","qargo_checker_qleisli":"0.3.0","verifier":{{"kind":"embedded-rust"}},{commits}}}"#
            ),
            format!(
                r#"{{"schema":1,"qleisli":"0.3.0","std":"0.3.0","std_kind":"directory","qargo":"0.2.1","qargo_checker_qleisli":"0.3.0","verifier":{{"kind":"external","protocol":1,"path":"lib/verifier"}},{commits}}}"#
            ),
            format!(
                r#"{{"schema":3,"qleisli":"0.3.1","std":"0.3.1","std_kind":"embedded","qlirgo":"0.3.1","qlirgo_checker_qleisli":"0.3.1","verifier":{{"kind":"qleisli-kernel","path":"libexec/qleisli-kernel"}},{commits}}}"#
            ),
        ];
        let manifest = root.join("toolchain.json");
        for seed in &seeds {
            std::fs::write(&manifest, seed).unwrap();
            let toolchain = Toolchain::linked("dev", &root, host).unwrap();
            assert!(toolchain.manifest.is_some());
        }
        let mut generator = Mutator::new(0x5eed_70c1);
        let mut accepted = 0;
        for _ in 0..20_000 {
            let seed = &seeds[generator.below(seeds.len())];
            std::fs::write(&manifest, generator.mutated(seed.as_bytes(), 3)).unwrap();
            let Ok(toolchain) = Toolchain::linked("dev", &root, host) else {
                continue;
            };
            accepted += 1;
            assert_eq!(toolchain.root, root);
            let manifest = toolchain.manifest.as_ref().unwrap();
            assert_eq!(manifest.host, host);
            let (_, version, checker) = manifest.suite().unwrap();
            for value in [&manifest.qleisli, &manifest.std, version, checker] {
                assert_eq!(ExactVersion::parse(value).unwrap().to_string(), *value);
            }
            if let Some(path) = manifest.verifier.path() {
                let resolved = root.join(path).canonicalize().unwrap();
                assert!(
                    resolved.starts_with(&root) && resolved.is_file(),
                    "{path:?}"
                );
            }
            crate::selection::show(&toolchain, &crate::selection::Source::CommandLine).unwrap();
        }
        assert!(accepted > 0);
    }
}
