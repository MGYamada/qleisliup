# Publishing the source package

Version 0.1.8 is prepared for source distribution on crates.io and GitHub.
Registry upload requires separate authorization. Production Qleisli
distribution, manager artifacts, endpoints, and trust roots remain a separate
task. See the [implementation plan](implementation-plan.md).

## Package contents

Cargo.toml is the product version source and restricts publication to crates.io.
Its explicit include list contains both executable sources, Cargo.lock,
the pinned rust-toolchain.toml, README,
CHANGELOG, Apache-2.0 LICENSE, NOTICE, the security policy, working guidelines,
design/release docs,
integration tests, native fixture sources, CLI/runtime smoke scripts, and the
reusable developer-tool guard with its negative checks. Cargo adds
the normalized manifest, original manifest, and VCS information when available.
CI configuration, the dependency audit configuration, the ownership check that
needs sudo, build output, local manager state, and prebuilt binaries are not
included. There is no public Rust library.

Test sources generate isolated signing keys only when tests run. They do not
provide production trust roots or a runtime endpoint override.

## Preflight

Use a clean checkout of the intended release commit. Verify that Cargo.toml,
Cargo.lock, README, the specification, implementation plan, and release notes
agree on the product version, and that CHANGELOG records the actual changes.
Retain historical version examples and prior release notes.

Run these checks with the primary Rust 1.99.1 toolchain and independently with
Rust 1.85.0 (MSRV). Select the intended compiler for Cargo and rustfmt, and
inspect the supported-host CI results:

```sh
cargo build --frozen
cargo test --frozen --all-targets
cargo fmt --all --check
rustfmt --edition 2024 --check tests/fixtures/proxy_tool.rs
rustfmt --edition 2024 --check tests/fixtures/manager_tool.rs
cargo clippy --frozen --all-targets -- -D warnings
sh scripts/check_cli.sh target/debug/qleisliup
cargo build --release --frozen --bins
sh scripts/check_runtime_guard.sh
sh scripts/check_cargo_free.sh target/release/qleisliup
git diff --check
```

### Qualify the upstream pair

For Qleisli and qlirgo 0.3.1, prepare a directory with the verified compiler,
matching native kernel, and four qlirgo executables. Use the host's native
artifacts and verify the upstream release checksums. Record the compiler and
kernel commit and whether any component was built locally from published
sources. Build the manager candidate using the pinned Rust toolchain.

```sh
cargo build --release --frozen --bins
QLEISLIUP_QUALIFY_BIN=/absolute/path/to/verified/bin \
QLEISLIUP_QUALIFY_MANAGER="$PWD/target/release/qleisliup" \
QLEISLIUP_QUALIFY_QLEISLI_COMMIT=e36e64bee474b5bef58b7bb258778b3c89c5a2c9 \
cargo test --frozen --bin qleisliup qualify_published_pair_with_manager_candidate -- --ignored
```

This opt-in test uses isolated TUF metadata. It starts from the bin layout and
ledger file that qleisliup 0.1.6 published, installs the toolchain, and updates
the test manager to the actual release candidate. It checks that the update
names the absent `qlilint` link without creating it or changing the ownership
marker, adds the link by hand, and compares direct and proxied checks and lint
operations with developer tools trapped on PATH.

### Verify the source package

Audit the exact Cargo.lock with a
current RustSec database using `cargo audit`; resolve reported vulnerabilities
before publication and record the auditor/database versions. Also dispatch the
repository's dependency audit workflow for the release commit and confirm that
it passes. It runs `cargo deny` with `deny.toml` and checks advisories, yanked
versions, licenses, and sources. Then inspect and verify the archive:

```sh
cargo package --list --frozen
cargo package --locked
cargo publish --dry-run --locked --registry crates-io
```

`cargo package` builds the extracted archive to catch missing source files;
`cargo publish --dry-run` performs the upload preparation without uploading.
Packaging may query the crates.io index even after a locked dependency fetch,
so CI uses `--locked` for this step and `--frozen` for builds, tests, and lints.
Do not skip package verification. For review of uncommitted preparation changes,
`--allow-dirty` can be added locally; the actual release candidate must be clean.
Use `--offline` for a cached dry run when registry access is unavailable, and
record that the live registry and account permissions were not checked.

The archive is written to `target/package/qleisliup-0.1.8.crate`. Check that
LICENSE, NOTICE, Cargo.lock, both executable entry points, and native fixtures
are present. Test the extracted source as well:

```sh
cd target/package/qleisliup-0.1.8
cargo test --frozen --all-targets
cargo build --frozen
sh scripts/check_cli.sh target/debug/qleisliup
cargo build --release --frozen --bins
sh scripts/check_runtime_guard.sh
sh scripts/check_cargo_free.sh target/release/qleisliup
```

For a local installation check, use an isolated temporary Cargo `--root` with
`cargo install --path . --locked --offline --root <temporary-directory>`.
Check both installed binaries' help/version output. This does not authenticate
Qleisli distribution or create proxy links, a manager home, or bootstrap ownership.

Actual publication requires separate authorization and registry access. Confirm
crate ownership/name availability, the intended version's availability, and the
final CI results at that time. Tagging and GitHub releases are separate operations.

Cargo behavior is documented in the official [package command](https://doc.rust-lang.org/cargo/commands/cargo-package.html),
[publish command](https://doc.rust-lang.org/cargo/commands/cargo-publish.html), and
[manifest reference](https://doc.rust-lang.org/cargo/reference/manifest.html).

## GitHub release

Immutable releases were enabled for this repository on 2026-12-08. A release
published from then on is fixed at publication:

- its tag cannot be moved, and cannot be deleted while the release exists;
- its assets cannot be modified or deleted;
- its title and notes stay editable;
- its tag name can never be used again, even after the release is deleted.

Releases published earlier, 0.1.7 and before, are not covered. GitHub does not
document whether an asset can be added after publication, so treat the asset
list as final when the release is published.

Create every release in this order:

1. Create a signed tag for the reviewed release commit, verify it, and push
   it.
2. Create the release as a draft for that tag.
3. Attach every asset to the draft: the verified `.crate` archive and
   `SHA256SUMS`.
4. Check the draft. Its tag must name the release commit, and each attached
   asset must be the local file that `SHA256SUMS` lists.
5. Publish the draft.

```sh
git tag -s v<version> -m "qleisliup v<version>" <release-commit>
git tag -v v<version>
git push origin v<version>
gh release create v<version> --draft --verify-tag \
  --title "qleisliup v<version>" --notes-file <notes> \
  target/package/qleisliup-<version>.crate SHA256SUMS
git ls-remote origin 'refs/tags/v<version>^{}'
gh release view v<version> --json tagName,isDraft,assets
gh release edit v<version> --draft=false
```

`git ls-remote` prints the commit that the pushed tag names. Do not read it
from the draft: its `targetCommitish` field holds a branch name. Each asset in
the `gh release view` output carries its SHA-256 `digest`. Compare it with
`SHA256SUMS` and with the local file, or download the draft's assets and
compare the bytes.

Signing needs a GPG or SSH key that Git is configured to sign with
(`user.signingkey`, and `gpg.format ssh` for an SSH key). GitHub marks the tag
verified only when that key is registered on the maintainer's account as a
signing key. `git tag -v` fails for an unsigned tag, and for an SSH signature
it also fails until `gpg.ssh.allowedSignersFile` names the key. Tags up to
0.1.7 are unsigned lightweight tags and stay as they are.

Verify before pushing. The `protect-release-tags` ruleset refuses to update or
delete a `v*` tag, so a pushed tag cannot be signed again or corrected.

`--verify-tag` stops when the tag is not on the remote. Do not let the release
create the tag with `--target`: a tag that GitHub creates for a release is
lightweight and carries no signature.

Never publish first and attach afterward. Correct a mistake found after
publication with a new version. Do not delete the release to repair it: the
assets would be gone and the version's tag name could not be used again.

GitHub records an attestation for each immutable release that covers its tag,
commit, and assets. `gh release verify v<version>` and
`gh release verify-asset v<version> <file>` check it. The attestation is an
audit aid for the source release. It is not a trust root for the manager and
does not replace TUF.

This section describes the order and authorizes nothing. Creating a tag or a
release still requires separate authorization.
