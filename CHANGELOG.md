# Changelog

Product versions are independent of distribution and state schema versions.

## Unreleased

- Record the 0.1.8 release in the implementation plan, and bring the threat
  model's statement about release tags up to date. The 0.1.8 tag is signed and
  GitHub reports it verified. No setting enforces signing.
- Read the tagged commit from the remote when checking a draft release. The
  draft's `targetCommitish` field holds a branch name, not that commit.

## 0.1.8 - 2026-12-09

- Add adversarial tests without changing manager behavior. They cover every tar
  entry type and hostile names, modes, and sizes; the zstd window limit;
  delegated-role namespaces, signed lengths, signature thresholds, and the
  request, byte, file-count, and root-chain budgets; hostile signed manager
  manifests and channels; candidates that rewrite themselves during the version
  probe; and symlink, FIFO, socket, and directory substitution of the mutation
  lock, state files, declarations, release trees, and tools.
- Add deterministic fixed-seed mutation tests for archives, repository
  declarations, state, identity, and manifest records, and version, selector,
  and path parsers. They use an in-tree generator and add no dependency.
- Require managed directories to be owned by the effective user or by root, in
  addition to having no group or world write permission. Another user's
  directory is rejected whatever its mode, and the diagnostic names both user
  IDs. A manager run as root now rejects a home that another user owns.
- Bound a TUF metadata refresh to 120 seconds and each target read to 60
  seconds plus one second per 32 KiB of signed length. An expired deadline fails
  the operation, releases the mutation lock, and publishes no metadata
  generation.
- Enable arithmetic overflow checks in release builds, so an overflow stops the
  manager instead of wrapping silently.
- Add a threat model that maps each adversary and attack class to its defense
  and to the tests that hold it in place, and a production trust plan with the
  activation gate, a proposed role layout, a client checklist, and the options
  for verifying the first executable. Neither configures production trust.
- Document the draft, attach, check, publish order for GitHub releases. The
  repository now uses immutable releases, which fix a release's tag and assets
  when it is published.
- Update the pinned `serde_json` from 1.0.145 to 1.0.157 for RUSTSEC-2026-0649,
  RUSTSEC-2026-0650, and RUSTSEC-2026-0659. The lockfile replaces `ryu` with
  `zmij`. The locked build does not enable the `raw_value` feature that the
  first two advisories concern. qleisliup, tough, and olpc-cjson, the only
  crates that use `serde_json` here, deserialize no map with a boolean key.
- Add a dependency audit that runs `cargo deny` weekly and on each change to
  the dependency files. It fails on RustSec advisories, yanked versions,
  sources other than crates.io, and licenses outside an allow-list.
- Add a security policy that directs reports to GitHub private vulnerability
  reporting, and a Dependabot configuration for updates to the pinned GitHub
  Actions.
- Check the owner rule for managed directories in CI against real foreign and
  root ownership, and stop leaving the workflow token in the build checkout.
- Require a signed tag in the release order. Tags up to 0.1.7 stay unsigned.
- End the local-toolchain quickstart in the source installation guide with
  `qli +dev --help`. Qleisli 0.3.1 has no `--version` flag and rejects it as a
  usage error (#25).
- Name the proxy links that the managed bin lacks after a successful
  `qleisliup self update`, with the command that adds one. Self update still
  replaces only the manager: it creates no link and keeps the ownership marker.
  A bin bootstrapped by 0.1.6 has no `qlilint` link, and one bootstrapped
  before 0.1.6 also has no `qlirgo` or `qlinties` link (#24).
- Update the Cargo package, both executables, and current documentation to 0.1.8.

## 0.1.7 - 2026-12-07

- Update the locked `pin-project-lite` dependency to 0.2.19 after crates.io
  yanked 0.2.17.
- Update the README disclaimer to match qlirgo 0.3.1, replacing `qlinties`
  with `qlilint` in the list of tools. The `qlinties` proxy remains unchanged.
- Update the Cargo package, both executables, and current documentation to 0.1.7.
- Pin Rust 1.99.1 for primary builds and CI, with a separate Rust 1.85.0 lane.
  Add schema 3 toolchains and a `qlilint` proxy for Qleisli and qlirgo 0.3.1
  (#21).
- Preserve remembered release and manager history in bounded version records
  while continuing to read the legacy ledger (#11).
- Revalidate exact-install reuse inside the home mutation lock (#12).
- Check Linux mount IDs during stale directory cleanup where available (#13).
- Add `CLAUDE.md` alongside `AGENTS.md`. CI checks that the two files are
  byte-for-byte identical and each fits within 100 lines and 6,000 UTF-8 bytes.

## 0.1.6 - 2026-11-23

- Align the README disclaimer with qlirgo 0.2.0 by naming qlirgo and qlinties
  in the non-affiliation notice.
- Update the Cargo package, both executables, and current documentation to 0.1.6.
- Update the locked rustls dependency to 0.23.46 to address RUSTSEC-2026-0346
  through RUSTSEC-2026-0349.
- Update `tar` to 0.4.46 to address GHSA-3pv8-6f4r-ffg2.
- Update `rustix`, `tokio`, `url`, the `zstd` stack, `rustls-webpki`, and
  `webpki-root-certs` to address RustSec findings on Rust 1.85.
- Update `futures-util` to 0.3.32, removing the unmaintained `pin-utils`
  dependency (RUSTSEC-2026-0441).
- Support the Qleisli 0.3.0 and qlirgo 0.2.0 toolchain pair with schema 2
  manifests and receipts, `qlirgo` and `qlinties` proxies, and native kernel
  selection. Existing schema 1 releases and bootstrap layouts remain usable.

## 0.1.5 - 2026-10-11

- Expand README's independence notice to include qleisliup and qleisliup-init,
  use lowercase qargo consistently, and replace the opening tagline with it.
- Add README's attribution that Rust and Cargo are trademarks of the Rust
  Foundation.
- Update the Cargo package and both executable version outputs to 0.1.5;
  synchronize current documentation and add release preparation notes.
- Keep runtime behavior, dependency versions, and state formats unchanged.

## 0.1.4 - 2026-10-09

- Update the Cargo package and both executable version outputs to 0.1.4.
- Synchronize current documentation and add version preparation notes; retain
  historical release records.
- Replace README's current status with a temporary development suspension
  notice at 0.1.4 while the maintainer focuses on Qleisli itself; remove all
  subsequent README sections.
- Preserve optional source installation and native build prerequisites in a
  dedicated guide; update current references and pin historical README links
  to their corresponding release tags.
- Keep runtime behavior, dependency versions, and state formats unchanged.

## 0.1.3 - 2026-10-07

- Update the Cargo package and both executable version outputs to 0.1.3.
- Synchronize current documentation and add version preparation notes; retain
  historical release records.
- Clarify in the README that Qleisli, Qargo, qlippy, qlifmt, and qlidoc are
  independent projects without affiliation, endorsement, or sponsorship from
  the Rust Project or the Rust Foundation.
- Keep runtime behavior, dependency versions, and state formats unchanged.

## 0.1.2 - 2026-10-03

- Adopt separate Rust/Lean distribution-time dependency resolution and
  project-local Python environments, with separate wheel/PyPI delivery, exact
  Python locks, explicit compiler handoff, and upstream compatibility gates.
- Extend the restricted-PATH native runtime check to Lean, Python, environment
  managers, and native build tools; expose a reusable maintainer command guard
  and check that swallowed tool failures still reject a scenario.
- Include the guard and its checks in source packages and the existing six-job
  CI matrix. Real bundles, native Lean delivery, Python compatibility CI, and
  production trust remain separate acceptance work.
- Create owned home/state/staging directories with mode 0700 regardless of a
  permissive umask; reject existing group/world-writable owned directories,
  including during offline state and release inspection (#7).
- Randomize exclusive state-write temporary names and reclaim bounded batches
  of crash-left current and legacy temporaries under the mutation lock, without
  following links or touching committed records (#8).
- Share the exact six-character ASCII alphanumeric generation-name rule between
  TUF pointer loading, staging allocation, and stale cleanup; preserve active
  generation protection by filesystem identity (#9).
- Exclude macOS Finder metadata from the explicit source package include list.

## 0.1.1 - 2026-10-03

- Update tar to 0.4.45 to address RUSTSEC-2026-0067 and RUSTSEC-2026-0068;
  retain the manager's own bounded extraction and archive-entry restrictions.
- Prepare crates.io publication with package keywords, categories, documentation
  metadata, and a crates.io-only publication setting.
- Define the source package contents explicitly, including LICENSE, NOTICE,
  the locked dependency graph, documentation, tests, and native test fixtures.
- Document Cargo installation, explicit proxy setup, external-manager updates,
  and package validation; retain unconfigured production distribution and trust.
- Add source package verification to the existing compiler/host CI matrix.
- Derive the proxy version assertion from Cargo.toml and make the CLI smoke
  check read the package version correctly from Cargo-normalized manifests.
- Make Cargo-free native installation and exact version management the explicit
  end-user goal; document the remaining artifact, trust, and clean-host work.
- Add native release candidate builds to CI and a restricted-PATH runtime smoke
  check that rejects invocation of Rust developer tools during local operations.
- Normalize authenticated archive executables to mode 0755 and data files to
  0644; retain rejection of privileged modes and missing executable bits (#2).
- Resolve `default stable` again under the home mutation lock before validating
  and saving its exact version, avoiding a concurrent channel-update race (#3).
- Reclaim bounded abandoned install/removal, metadata, bootstrap, and update
  staging under the home lock, preserving committed state and rejecting unsafe
  filesystem substitutions (#4).

## 0.1.0 - 2026-10-03

- Start a std-only Rust 2024 executable with Rust 1.85 as the MSRV, tracked
  Cargo.lock, and unsafe code forbidden.
- Implement help and version output; reject management commands explicitly.
- Adopt the exact, immutable, authenticated, explicit, independent toolchain
  lifecycle contract and document the ordered implementation stages.
- Add build, formatting, lint, and CLI smoke checks for the initial host matrix.
- Establish Apache-2.0 licensing and repository working guidelines.
- Implement Stage 1 offline selection with complete exact SemVer identities,
  closed repository declarations, nearest-parent discovery, and explicit
  override/environment/repository/default precedence without fallback.
- Add show/list/which, exact installed-release defaults, and atomic pin/settings
  writes with process-scoped mutation locks and symlink/special-file rejection.
- Validate local internal manifests, receipts, remembered release identities,
  complete inventories, and external verifier arrangements without executing tools.
- Distinguish qargo's linked checker and installation-time authentication history;
  keep stable resolution dependent on authenticated channel history.
- Add parsing/filesystem dependencies and isolated local selection/mutation tests;
  extend CI to fetch locked dependencies and run tests before offline validation.
- Implement Stage 2 canonical local link/unlink registration with atomic locked
  updates; accept compiler-only builds and keep them visibly unauthenticated.
- Dispatch qli/qleisli/qargo/qlippy/qlifmt/qlidoc through Unix symlinks using
  absolute-path execve; preserve OS arguments, streams, PID, cwd, and tool status.
- Propagate the selected toolchain/home and prepend its bin for nested calls;
  reject missing tools, recursive manager targets, and implicit shell fallback.
- Add a fixed nix process dependency, native process fixtures, concurrent link
  mutation tests, and registration/proxy CLI smoke coverage.

- Implement Stage 3 with tough 0.24.0, enabled expiry checks, bounded metadata
  transport, persistent rotated roots/rollback state, and atomic datastore snapshots.
- Add authenticated exact/stable installs, override-independent repository sync,
  offline stable inspection/default freezing, and removal with retained identities.
- Verify target streams to completion before bounded tar.zst extraction; reject
  links, special/duplicate/traversal paths, privileged modes, and supplied receipts.
- Validate component manifests/inventory, persist immutable identities, and publish
  complete installations by exclusive same-filesystem rename under the home lock.
- Add signed fixture repositories, rotation/expiry/rollback/republication tests,
  transaction failure and process-kill/retry coverage; preserve unconfigured
  production endpoints/root and test-only keys outside the production binary.
- Compact superseded delegated metadata after validating the working store;
  retain signed snapshot version floors and delegated rollback rejection.
- Apply metadata transport caps by the repository-load phase, allowing target
  endpoints beneath the metadata URL to serve larger authenticated artifacts.
- Reject archive directory aliases caused by filesystem case folding or Unicode
  normalization instead of merging distinct archive paths.
- Reject oversized link registry writes before replacement, preserving the
  readable prior registry on failure; add regressions for all four review fixes.

- Implement Stage 4 with a native qleisliup-init in the same Cargo package and
  the shared private core; keep qleisliup as the default Cargo run target.
- Authenticate the independent manager channel/manifest/executable with tough;
  remember immutable host/version identities and reject channel/current downgrades.
- Stage and version-check a native manager before atomic publication; bootstrap
  publishes the manager, ownership marker, and six proxies as one bin directory.
- Require bootstrap ownership, matching manager identity, and intact proxies for
  self-update; refuse external installations and replace only the managed executable.
- Persist manager identities before replacement and report post-publication errors
  truthfully; preserve prior managers on pre-publication failures and safe retries.
- Add signed manager fixtures, ownership/timeout/republication/concurrency tests,
  process-kill/retry checks, public bootstrap/update CLI tests, and two-binary smoke
  coverage. Production endpoints/root remain unconfigured and fixture keys test-only.
- Canonicalize both manager paths during ownership checks; accept invocation
  aliases of the owned executable while retaining destination, hardlink, and
  authenticated identity validation.
- Terminate version-probe process groups on success and failure, keeping the
  leader waitable until signalling; handle macOS's exited-group behavior only
  after confirming that the group has disappeared. Add native helper regressions.
- Reject archive file/directory aliases of the installer receipt using exclusive
  destination creation; add signed archive and public invocation regressions.

This GitHub source release includes no prebuilt binaries or production TUF
configuration. The package is not published to crates.io.
