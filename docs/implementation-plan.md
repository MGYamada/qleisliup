# qleisliup 0.1.8 implementation plan

## Delivery boundary

Development is temporarily suspended at version 0.1.8 while the maintainer
focuses on developing Qleisli itself.

The current delivery is **Stage 4: bootstrap and manager self-update**, following
offline selection, exact defaults/pins, local links, Unix proxies, and TUF
transactional toolchain installation, together
with the adopted [specification](specification.md), development files, tests,
and CI. Production endpoints/trust remain unconfigured. The Cargo package
version is 0.1.8, prepared for source distribution on crates.io and GitHub. The
package includes no prebuilt manager binary or available Qleisli distribution.

Current development and release CI pin Rust 1.99.1 and validate Rust 1.85.0
separately. qleisliup owns no Lean or Mathlib build or CI environment. The
upstream native kernel carries its own versioned toolchain provenance.

The Qleisli and qlirgo 0.3.1 pair uses schema 3 manifests and receipts,
with a `qlilint` proxy and native kernel selection.
The Qleisli 0.3.0 and qlirgo 0.2.0 pair uses schema 2 manifests and receipts,
with `qlirgo` and `qlinties` proxies and native kernel selection. Schema 1
toolchains and schema 1 and 2 bootstrap ownership remain supported.

Keep delivery in this order: **local selection → links and proxies → TUF and
transactional installation → bootstrap and self-update**. Each later stage
requires an explicit follow-up implementation task. Upstream component changes
belong to the Qleisli and qlirgo repositories.

The next requested delivery goal is **Cargo-free end-user installation and
version management**. The native client implementation is present; native
distribution and production activation are tracked below as Stage 5. Source
publication to crates.io remains an optional installation channel.

## Stage 0: design and scaffold

**Completed startup baseline.** The original executable used the standard
library alone; Stage 1 adds fixed parsing/filesystem dependencies.

- Keep one Cargo package, Rust edition 2024, MSRV 1.85, Apache-2.0, and unsafe
  code forbidden. Track Cargo.lock. Do not add dependency placeholders, a public
  Rust library, empty subsystem modules, proxies, or a bootstrap executable.
- Implement help/version and explicit rejection of unsupported invocations.
  Derive runtime version output from Cargo.toml. No manager state or network I/O.
- Keep README, help, changelog, and specification synchronized about implemented
  behavior. Describe later CLI/format examples as planned and illustrative.
- CI builds, checks formatting, denies clippy warnings, and runs the CLI smoke
  check on Rust 1.85.0 and stable on all three initial hosts. CI does not publish.

Acceptance: build/format/lint checks pass; help/version succeed; lifecycle and
invalid invocations fail with status 2 and stderr diagnostics. The smoke check
uses an isolated manager home and confirms no manager state is created.

### Startup validation, 2026-10-02

Local validation on macOS ARM64 (`aarch64-apple-darwin`):

| Compiler | Build | Formatting | Clippy, warnings denied | CLI smoke |
| --- | --- | --- | --- | --- |
| Rust 1.85.0 | Passed | Passed | Passed | Passed |
| Rust 1.98.1, installed Homebrew stable release | Passed | Passed | Passed | Passed |

At the startup baseline, Cargo metadata confirmed one executable package and no
dependencies. Local documentation links, the illustrative release JSON,
source/document whitespace,
and shell syntax were checked. The CI YAML was parsed and its six compiler/host
combinations checked for assigned runners. Linux and macOS x86_64 execution,
and the remote CI workflow itself were not run locally. This table records only
the help/version scaffold; Stage 1 validation is recorded separately below.

## Stage 1: local selection and inspection

**Completed.** Internal exact-version and selector types,
repository declaration parsing/discovery, home/state loading, and a local
resolver return the chosen identity, source, and path. The package remains a
single binary at this checkpoint, with no qargo-facing library API. Show/list/which inspect without
executing tools; leading selectors apply to show/which. Exact defaults require
an existing complete release. Pin writes only in the current directory and
does not require an installation.

Fixed semver, serde/serde_json, toml, and Unix rustix dependencies implement the
parsing and filesystem boundary; tempfile is test-only. Track the locked graph
and keep Rust 1.85 support. Metadata reads are bounded, schemas are closed,
and symlink/special-file records fail. Atomic writes use synced temporary files,
rename, and process-scoped home/destination-directory locks. Malformed existing
settings/declarations are preserved on validation failure.

At this stage, stable resolution failed until Stage 3 supplied authenticated
channel handling; manually writing a channel record could not enable it.
Existing local registrations were inspectable; Stage 2 added registration and
process dispatch below.
Release inspection validates inventory and manifest/receipt/remembered identity
agreement, without claiming current integrity or re-authenticating distributions.

| Acceptance scenario | Required result |
| --- | --- |
| Exact versions, including valid prerelease/build metadata | Preserve their complete identity. |
| Stable/range/linked/shortened version in a repository declaration | Reject; no interpretation as a release constraint. |
| All four selection sources present | Leading override wins; then test each source after removing higher priorities. |
| Empty override, malformed nearest declaration, missing selected release | Fail at the selected source without fallback. |
| Nested directories and declarations | Choose nearest declaration; search to filesystem root. |
| `pin` in a nested directory | Write only there; do not change an ancestor declaration or global default. |
| Invalid or unsupported state schema; invalid QLEISLIUP_HOME | Fail explicitly. |
| Read-only inspection or help/version | No state creation, network requests, or tool execution. |
| Exact default with malformed selection overrides | Use the explicitly requested installed release; do not interpret unrelated selection sources. |
| Missing/inconsistent manifest, receipt, remembered identity, or required executable | Reject the release; preserve the old default. |
| qargo checker differs from the selected compiler | Display both identities and the independent checker boundary. |
| Embedded/external verifier records | Require only the actual external executable/protocol; embedded Rust has no external protocol. |
| Existing compiler-only local registration | Inspect as linked/local/unauthenticated; a missing requested tool fails. |
| Oversized metadata, symlink destination, or non-UTF-8 override | Reject explicitly without executing a tool. |
| Concurrent pin/default writers | Leave complete valid files, remove owned temporary files, and release locks after process exit. |
| Stable selection without an authentication implementation | Fail even when a local channel-shaped fixture exists. |

### Stage 1 validation, 2026-10-02

The suite contains 3 identity unit tests and 21 CLI integration tests. Fixtures
live in isolated temporary homes; executable markers detect accidental tool
execution. Synthetic local receipts test consistency, not TUF authentication.
CI now fetches locked dependencies, then builds, tests, lints, and runs the smoke
check offline on both Rust versions for all three initial hosts.

Local validation on macOS ARM64 (`aarch64-apple-darwin`):

| Compiler | Build | Tests | Formatting | Clippy, warnings denied | CLI smoke |
| --- | --- | --- | --- | --- | --- |
| Rust 1.85.0 | Passed | 24 passed | Passed | Passed | Passed |
| Rust 1.98.1, installed Homebrew stable release | Passed | 24 passed | Passed | Passed | Passed |

These build/test/lint/smoke commands used the locked dependency graph offline.
The package remains a single executable. Local document links, illustrative JSON,
source/document whitespace, shell syntax, and the CI compiler/host matrix were
also checked. Linux and macOS x86_64 execution and remote CI have not been run
locally; the workflow is configured to check those hosts.

At this checkpoint process dispatch was deferred to Stage 2. Network installation,
root rotation, archive extraction, bootstrap, and self-update remain deferred.

## Stage 2: local links and Unix proxies

**Completed local process stage.** Link/unlink validate and persist canonical
local registrations with atomic locked updates. Compiler-only builds are valid;
optional manifests must be consistent, and all links remain unauthenticated.
Duplicate registrations fail until unlinked; unlink also removes broken records
without deleting the build directory.

Multicall symlink dispatch selects qli/qleisli/qargo/qlippy/qlifmt/qlidoc and
uses the absolute tool path with nix execve. Preserve OS argument bytes, PID,
streams, cwd, and tool exit/signal status. Pass the resolved toolchain/home and
prepend its bin for nested calls; qargo's same-release auxiliaries remain siblings.
Reject missing tools, symlinks/special files, recursive manager identities,
and exec failures without another toolchain, PATH search, or implicit shell.
At this stage, no command created proxy symlinks automatically; development links
could reference the build output. Stage 4 adds managed bootstrap below.

| Acceptance scenario | Required result |
| --- | --- |
| Compiler-only local link | Compiler runs; missing qargo/auxiliary tools fail without PATH fallback. |
| Link without a manifest | Display local/unauthenticated and unknown component versions. |
| `qli` and `qleisli` on the same selection | Execute the same compiler file. |
| Leading override, arguments with spaces/non-UTF-8 bytes, forwarded flags | Remove only the selector and preserve the remaining arguments. |
| Stdin/stdout/stderr, working directory, exit codes, signals | Observe the selected process's behavior without an intermediary shell. |
| Nested proxy call from a selected tool | Retain the parent's resolved selection. |
| Missing/broken tool, or link recursively targeting the manager | Fail explicitly; never recurse or borrow another tool. |
| qargo's embedded checker differs from standalone compiler | Display both identities; make no claim that proxying changes qargo checking. |
| All proxy invocations with a blocked network transport | Work or fail locally; make zero download/refresh requests. |
| Concurrent distinct/duplicate registrations and unlinks | Preserve independent names; exactly one duplicate registration succeeds. |
| Invalid or symlink link state; invalid build/manifest | Fail and preserve existing records; no registration is published. |
| Unset/empty/non-UTF-8 PATH; bin path containing `:` | Preserve representable PATH bytes; reject an unrepresentable bin before exec. |
| Executable text without a shebang or missing interpreter | Report exec failure; never reinterpret text through a shell. |

Use temporary test executables to check process transport. Do not invoke real
package management or compilation through a proxy test. Upstream identity JSON
and an external captured-source checker protocol remain separate prerequisites
for a future qargo migration, not gates for these process tests.

### Stage 2 validation, 2026-10-02

Local validation on macOS ARM64 (`aarch64-apple-darwin`), with the locked
dependency graph and no network during build/check execution:

| Compiler | Build | Tests | Formatting | Clippy, warnings denied | CLI smoke |
| --- | --- | --- | --- | --- | --- |
| Rust 1.85.0 | Passed | 40 passed | Passed | Passed | Passed |
| Rust 1.98.1, installed Homebrew stable release | Passed | 40 passed | Passed | Passed | Passed |

The total comprises 3 identity unit tests, 21 selection/state integration tests,
and 16 link/process integration tests. The latter compile a standalone native
fixture, exercise all six symlink names, and verify byte-preserving arguments,
PID/streams/cwd/status, SIGTERM, nested PATH selection, sibling tools, concurrent
registration, and failure paths. The CLI smoke check separately registers a
compiler-only script build, forwards tool flags through both compiler aliases,
and unlinks without deleting the build.

A seventeenth link/process case uses a non-UTF-8 directory name and is Linux-only
because macOS filenames require Unicode. It is configured for CI and has not
been run locally; arbitrary non-UTF-8 process arguments/PATH bytes were checked
on macOS. The fixed nix 0.29.0 dependency and its locked graph compile on Rust
1.85.0. Local document links, JSON examples, whitespace, shell syntax, and the
six-job CI matrix were checked. Linux, macOS x86_64, and remote CI execution
remain unperformed locally. TUF/install/bootstrap/self-update cases remain
deferred to the following stages.

## Stage 3: TUF and transactional release installation

**Current delivery, implemented with isolated fixtures.** Use tough 0.24.0,
locked dependencies, enabled expiry, immutable datastore generations, and a
persisted trusted root. No production endpoint/root or trust override is enabled.

Integrate tough after validating its complete dependency graph on Rust 1.85 and
the host matrix. Pin/lock the adopted dependencies and document their actual
build requirements. Keep expiration enforcement enabled. Use a persistent
metadata datastore and persist the rotated trusted root; never restart each
refresh from temporary state or an old embedded root while ignoring saved trust.

Build isolated test TUF repositories with fixture-only keys. Inject
transport at the internal boundary so expiry, rotation, and failure tests do not
depend on live production services. Test trust roots must be unreachable from
the production build configuration. No production signing keys are generated
or configured in the executable. tough uses the real clock and persisted last
observed time; deterministic dates in 2000/2100 cover expiry and clock rollback
without disabling `Safe` or introducing a production clock override.

Implement authenticated channel/manifest/artifact lookup, preserved identities,
safe tar.zst extraction, internal inventory validation, receipts, state locking,
and same-filesystem publication. Add install/sync/uninstall and stable-aware
default selection. Already installed exact releases stay usable offline.

| Acceptance scenario | Required result |
| --- | --- |
| `sync` with a CLI/environment selection override | Target the nearest repository declaration and ignore overrides. |
| Stable default followed by a newer stable install | Resolve/store the original exact installed version; later installs do not change the default. |
| Valid root rotation across multiple intermediate roots | Accept sequentially using the old/new threshold rules; persist updated trust. |
| Invalid signature, missing delegation, skipped root version | Reject without publishing an installation. |
| Expired metadata, timestamp/snapshot rollback, mix-and-match metadata | Reject using TUF; do not disable expiry to recover. |
| Repeated refresh after process restart | Retain metadata rollback protection and channel high-water marks. |
| New signed channel points to an older software version | Reject the semantic downgrade; allow an explicit exact older release install. |
| Changed release manifest/artifact under a known identity, including after uninstall | Reject republication; keep the remembered digest. |
| Incorrect size/digest or error at the end of the download stream | Never unpack or publish the unverified bytes. |
| Qleisli/std mismatch, wrong host, false component arrangement, absent inventory | Reject before final rename. |
| Embedded stdlib/verifier bundle | Accept without requiring a nonexistent std directory, verifier executable, or protocol. |
| External verifier bundle | Require its declared executable and actual protocol fields. |
| Absolute/traversal paths, links, special files, duplicates, decompression-limit violations | Reject without writing outside staging. |
| Payload file/directory aliases of the installer receipt | Reject using the extraction filesystem's naming rules before identity persistence or publication. |
| Concurrent installs or interrupted state updates | Serialize mutation and expose only complete final installations. |
| Failure at each transaction boundary | Preserve existing releases/defaults; clean owned temporary data where possible. |
| Crash after identity persistence but before rename | Retry the same authenticated identity safely; no half-installed entry. |
| Receipt inspection or local file modification | Report past authentication; do not claim current integrity or correctness. |

Exercise archive inventory and host executable compatibility independently of
Rust build success. Validate real bundles with their pinned upstream components
before announcing compatibility. The current qargo 0.1.5 Linux ARM64 limitation
does not become supported through this installer.

### Stage 3 validation, 2026-10-02

Local validation on macOS ARM64 (`aarch64-apple-darwin`), using the locked graph
offline after explicitly fetching dependencies:

| Compiler | Build | Tests | Formatting | Clippy, warnings denied | CLI smoke |
| --- | --- | --- | --- | --- | --- |
| Rust 1.85.0 | Passed | 64 passed | Passed | Passed | Passed |
| Rust 1.98.1, installed Homebrew stable release | Passed | 64 passed | Passed | Passed | Passed |

The total is 25 unit tests (including the subprocess fixture entry), 23 local
selection/CLI tests, and 16 link/process tests. Internal TUF fixtures use test-only
Ed25519 keys, consistent snapshots, separate delegated release/channel roles, and
synthetic bundles; no live service or production signing ceremony is involved.

Performed checks include signed installs and historical receipts; embedded and
external arrangements; qargo checker differences; exact offline reuse; stable
high-water marks/default freezing; CLI/environment-independent nearest-pin sync;
sequential root rotation persisted even after a later failed refresh; signature,
expiry, timestamp/snapshot rollback, backward clock, delegation, and metadata
mix-and-match rejection; corrupt cached state; immutable identities after removal;
final digest/length and late transport errors; signed metadata above the absolute
transport limit; unsafe paths/links/special files/duplicates/privileged modes;
individual extraction bounds, truncated frames, and hidden trailing payloads;
manifest/host/binding/inventory mismatches; concurrent installs; eight injected
transaction boundaries; and an actual killed subprocess after durable identity
persistence, followed by retry with the old release/default intact.

The CLI smoke check confirms unconfigured new installs fail with status 1 and
produce no success output or home, while help/version, local registration, and
both compiler proxy names continue working. The final filesystem pass also syncs
new directory entries/ancestors, so durable records do not depend on an unsynced
home or metadata parent. Local document links, JSON examples, whitespace, shell
syntax, and the six-job CI YAML/matrix passed. CI installs native Linux build
prerequisites for aws-lc/zstd and checks both compilers on the initial hosts.

Linux/macOS x86_64 and remote CI execution remain unperformed locally. The
Linux-only filename case remains configured for CI. Real compiler/qargo bundle
compatibility, live HTTPS behavior, production keys/thresholds/endpoints, storage
fault/power-loss testing, independent security review, bootstrap, and self-update
are not established by these fixture tests. Abandoned private transactions may
remain after process death; inspection ignores them. No release/tag/publication
or sibling-repository change was made.

### Stage 3 review validation, 2026-10-02

The [local review](review-stage3.md) reproduced and corrected four P2 defects:
superseded delegated cache accumulation, artifact limits selected by overlapping
URL prefixes, archive directory aliases, and oversized link registry writes.
Regression checks include delegated rollback after cache compaction and
byte-for-byte preservation of the prior registry after a rejected write.

Final checks ran on macOS ARM64 with the unchanged locked dependency graph:

| Compiler | Build | Tests | Formatting | Clippy, warnings denied | CLI smoke |
| --- | --- | --- | --- | --- | --- |
| Rust 1.85.0 | Passed | 68 passed | Passed | Passed | Passed |
| Rust 1.98.1, installed Homebrew stable release | Passed | 68 passed | Passed | Passed | Passed |

The total is 28 unit tests, 23 selection/CLI tests, and 17 link/process tests.
Both formatting checks include the standalone native proxy fixture. Document
whitespace/local links, shell syntax, and `git diff --check` also passed.
All prior Stage 3 tests were rerun; the host, production-service, power-loss, and
independent-audit limitations above still apply.

## Stage 4: bootstrap and manager self-update

**Implemented with unconfigured production trust.** The single Cargo package
builds qleisliup and qleisliup-init from the shared private core. No public
integration library is introduced, and qleisliup remains the default run target.
Bootstrap authenticates the independent manager channel/manifest/native target,
verifies a staged executable and its version, then atomically publishes the
manager, nine proxy links, and immutable ownership marker as one bin directory.
It requires an absent bin destination and leaves shell files and selection alone.

Self-update checks the managed path, ownership marker, hardlink count, local
digest/recorded running version, and proxy destinations; refuses external or stale
executables; authenticates the manager channel and immutable identities; and
rejects downgrade/republication. It stages within bin, persists authenticated
identities before rename, and replaces only the manager file. Existing TUF state,
toolchain records, releases, pins, defaults, links, proxies, and ownership marker
are preserved. After success it names each proxy link that the managed bin lacks
and the command that adds one, and creates none. Same-version refresh still
checks the authenticated manifest.
Errors after publication report the changed state truthfully; interrupted
pre-publication transactions preserve the old manager and can retry.

Production trust/endpoints remain a separate prerequisite; there is no CLI or
environment fixture source/root override. The initial bootstrap authenticity
method and production embedded root must be established through the release
prerequisites below before these commands can perform live installations.

| Acceptance scenario | Required result |
| --- | --- |
| Bootstrap into a fresh managed home | Install the authenticated manager and its proxy symlinks; no toolchain install. |
| Existing unrelated command at a destination | Refuse to overwrite it; leave it usable. |
| Unsupported host | Fail before downloading or changing state. |
| Invalid manager target, download/interruption/staging failure | Keep the old manager and its proxies usable. |
| Valid self-update | Replace only the manager; proxy links still work; pins/defaults/releases remain unchanged. |
| Self-update of a bin bootstrapped before a proxy name existed | Replace only the manager; name each absent proxy link and the command that adds one; create no link and keep the ownership marker. |
| Self-update proposes an older manager | Reject downgrade. |
| Cargo/package-manager-owned executable | Refuse self-replacement and name the owning installation method when known. |
| Managed executable invoked through a symlink or filesystem case alias | Accept its canonical path while retaining destination and identity checks. |
| Version probe starts helper processes | Terminate the probe group on success, timeout, excess output, abnormal exit, or version mismatch. |
| Install/sync of any Qleisli release | Never update qleisliup implicitly. |
| Same-version self-update after republication | Authenticate the manifest and reject changed remembered identity. |
| Concurrent updates by old processes | Publish once; reject the stale running version without modifying the winner. |
| Killed update after identity persistence | Keep the old manager usable and retry with the remembered candidate identity. |
| Completion error after executable rename | Report publication; the new version works with the existing marker and identity ledger. |
| Unconfigured production source or invalid public CLI | Fail without success output or creating manager state. |

### Stage 4 validation, 2026-10-02

Local checks ran on macOS ARM64 (`aarch64-apple-darwin`) with the unchanged
locked dependency graph, offline:

| Compiler | Build, both binaries | Tests | Formatting | Clippy, warnings denied | CLI smoke, both binaries |
| --- | --- | --- | --- | --- | --- |
| Rust 1.85.0 | Passed | 127 passed | Passed | Passed | Passed |
| Rust 1.98.1, installed Homebrew stable release | Passed | 127 passed | Passed | Passed | Passed |

There are 85 named cases: 42 shared unit cases (including two subprocess fixture
entrypoints), 23 selection/CLI cases, 17 link/process cases, and 3 public lifecycle
CLI cases. Cargo runs the shared 42-case unit suite in both binary harnesses,
giving 127 executions. After a test-only string-formatting lint correction, stable
format/clippy and the affected lifecycle CLI target were rerun successfully;
Rust 1.85.0 then passed its complete suite. Both standalone native fixtures were
format-checked. No Rust dependency was added or updated for Stage 4.

Signed fixture checks cover fresh bootstrap; six relative symlinks and untouched
shell state; absent-bin and unsupported-host boundaries; external, modified,
hardlinked, symlinked, or misdirected manager rejection; independent manager and
toolchain channels; same-version refresh and republication; channel/current
downgrade; manifest version/host/path/digest/size/inventory bindings; expired TUF
state; native executable/version/exit/output/timeout rejection; late target stream
errors; seven pre-publication failure points for both lifecycle operations;
concurrent updates and stale-process rejection; an actual process kill after
durable identity persistence and safe retry; and truthful errors after executable
rename with the new identity immediately usable. Previous Stage 1–3 checks were
also rerun in both harnesses.

The public CLI tests and smoke check confirm help/version work without state,
invalid syntax fails with 2, missing production configuration fails with 1 and
no success output/state creation, and external self-update uses the original
installation-method diagnostic. A synthetic managed copy of the real manager
fails closed without production trust while its compiler proxy remains usable.
Local document links/JSON/whitespace, shell syntax, Cargo package/binary identity,
and the six-job CI matrix were checked separately.

Linux/macOS x86_64 and remote CI execution remain unperformed locally. Actual
production URLs/root, bootstrap download authenticity, signing/rotation ceremony,
real host CPU/linkage compatibility, mount-point execution, power-loss/storage
fault testing, and independent security review remain separate release gates.
At this checkpoint, killed processes could leave private staging and automatic
cleanup was deferred. The subsequent issue fixes implement bounded reclamation.
No sibling checkout, release/tag/key ceremony, distribution publication, or
registry publication was changed.

### Stage 4 review validation, 2026-10-03

The [local review corrections](review-stage4.md) cover two P2 defects (manager
invocation aliases and surviving version-probe helpers) and one P3 defect
(archive aliases of the reserved installer receipt). Regression tests failed
against the previous implementation, then passed after correction. Process
cleanup also handles macOS's zombie-only group result without accepting a
live or inaccessible group. The existing rustix dependency enables its process
feature; dependency versions and Cargo.lock are unchanged.

Final checks ran on macOS ARM64 with the locked graph, offline:

| Compiler | Build, both binaries | Tests | Formatting | Clippy, warnings denied | CLI smoke, both binaries |
| --- | --- | --- | --- | --- | --- |
| Rust 1.85.0 | Passed | 135 passed | Passed | Passed | Passed |
| Rust 1.98.1, installed Homebrew stable release | Passed | 135 passed | Passed | Passed | Passed |

There are 89 named cases: 46 shared unit cases, 23 selection/CLI cases, 17
link/process cases, and 3 public lifecycle CLI cases. Both binary harnesses run
the 46-case unit suite, giving 135 executions. Four new unit cases cover signed
updates through invocation aliases, signed file/directory receipt aliases, failed
probe helper cleanup, and successful probe helper cleanup. The public managed
CLI case also checks invocation aliases. Formatting includes both standalone
native fixtures. An initial lint invocation selected Homebrew's clippy alongside
the MSRV compiler; the final MSRV lint check explicitly selected clippy 0.1.85
and passed, followed by the smoke check.

Local documentation links/anchors, whitespace, shell syntax, and lockfile
stability were checked. Linux/macOS x86_64, live production distribution, real
bundles, power-loss/storage faults, and an independent security audit remain
unperformed locally. Process-group cleanup covers inherited helpers and is not
a sandbox for authenticated code intentionally creating a different group or
session. Production trust/endpoints remain unconfigured; no sibling repository
or publication operation was changed.

## Version 0.1.1 packaging validation, 2026-10-03

Prepared the crates.io source package with an explicit include list, registry
metadata, Cargo installation/proxy instructions, and a
[publishing guide](publishing.md). Runtime behavior and dependency versions are
unchanged. The proxy test now derives the manager version from Cargo.toml, and
the smoke script reads only the package section of normalized Cargo manifests.

Local checks ran on macOS ARM64 (`aarch64-apple-darwin`):

| Compiler | Build, both binaries | Tests | Formatting | Clippy, warnings denied | CLI smoke, both binaries | Package verification |
| --- | --- | --- | --- | --- | --- | --- |
| Rust 1.85.0 | Passed | 135 passed | Passed | Passed | Passed | Passed |
| Rust 1.98.1, installed Homebrew stable release | Passed | 135 passed | Passed | Passed | Passed | Passed through publish dry-run |

Builds, tests, formatting, and lints used the locked graph offline. Initial
offline packaging attempts required uncached registry lookups; online
`cargo package --locked --allow-dirty` and
`cargo publish --dry-run --locked --allow-dirty --registry crates-io` then passed,
including compilation of the extracted package. The dry-run explicitly aborted
before upload. CI now verifies source packaging with `--locked` on its existing
six compiler/host jobs, permitting registry lookups for this step.

At this packaging checkpoint, both archives contained 41 files. LICENSE, NOTICE, the complete Cargo.lock,
executable entry points, native fixtures, and smoke script matched the checkout.
All test targets compiled from the extracted stable package, and 21 focused
cases passed: 17 link/proxy cases, 3 public manager CLI cases, and the signed
bootstrap case exercising the packaged native manager fixture. The normalized
manifest smoke check passed. A release-profile Cargo install from the extracted
source into an isolated directory also passed the complete smoke check and
reported version 0.1.1 for both installed executables.

Local documentation links/examples, shell syntax, whitespace, and unchanged
dependency lock entries were checked. The source was uncommitted for these
preparation checks; publication still requires a clean release candidate.
Linux/macOS x86_64 execution, remote CI, registry ownership/upload authorization,
and the production distribution/security gates below remain unverified here.
No registry upload, GitHub release, tag, or production distribution was created.

## Stage 5: Cargo-free end-user distribution

**Requested direction; production distribution remains planned.** Deliver a
verified native bootstrap plus prebuilt Qleisli toolchains for the initial three
hosts. Native CLI users must not need Cargo, rustc, Rust headers/libraries,
Lean/Lake, Python, a C/C++ compiler, or CMake. Python connections are separately
distributed and use project-local uv environments. See the
[delivery plan](cargo-free-installation.md) and
[environment dependency policy](environment-dependencies.md).

Current preparation builds both release-mode manager executables and checks
local CLI/link/proxy behavior with a restricted PATH whose Rust, Lean, Python,
and native build-tool names are failure traps. A reusable command guard and
its negative checks also support future real bundle scenarios. This is
configured for both Rust compilers on each CI host. Test fixtures do not
establish real toolchain installation or production authentication. No release
upload or production trust configuration is added.

Remaining delivery work, in order:

1. Validate independently produced native Qleisli/qlirgo bundles, exact component
   identities, embedded stdlib/verifier arrangements, and real host linkage.
2. Establish the production TUF authority, endpoint ownership, initial public
   root, rotation/expiry policy, and verified bootstrap acquisition method.
3. Configure the client with those approved public inputs and stage signed
   toolchain and manager targets through the separate release process.
4. On clean hosts without Rust/Lean/Python or native build tools, verify bootstrap,
   install, exact/default/project selection, offline execution, updates, and
   rejection of invalid distributions before making the end-user path available.

No download URL, signing identity, or initial compiler bundle version is inferred
from examples. Upstream source/build changes belong to their own repositories.

The adopted environment work proceeds from this repository's policy/runtime
checks to real Rust-built bundle validation, then a native Lean kernel only
after its upstream distribution/compatibility gates. Python wheel delivery,
exactly locked sample projects, and compatibility CI are a separate upstream
task. Keep interpreter/package acquisition outside native operations and retain
the current CLI, pin schema, verifier authority, and TUF trust boundary. No
cross-language dependency resolver or qlirgo build hooks are introduced.

### Preparation validation, 2026-10-03

On macOS ARM64, Rust 1.85.0 and Homebrew stable Rust 1.98.1 both passed locked,
offline release builds of qleisliup/qleisliup-init and the restricted-PATH runtime
smoke check. A negative check confirmed that invoking Cargo and swallowing its
failure still fails the wrapper. Both compiler builds produced ARM64 Mach-O
executables; inspection of the stable binaries found only system dynamic library
dependencies. This is local linkage evidence, not minimum-OS validation.

Both compilers also verified the updated 43-file source archive. Its extracted
runtime check script passed against the corresponding native release candidates,
including reading Cargo's normalized manifest. Documentation links/examples,
shell syntax, CI YAML and its six-job matrix, and whitespace checks passed.
The prior 135-execution Rust suites remain the code-validation checkpoint above;
this follow-up changed documentation, packaging, shell checks, and CI only.

No real compiler bundle, production trust root, endpoint, signature, or hosted
bootstrap was introduced. Other-host native execution, remote CI, successful
live installation/update without Rust, and clean-machine upstream compatibility
remain future acceptance work.

## Lifecycle issue validation, 2026-10-03

Issues #2–#4 are addressed by canonical archive file permissions, stable-default
resolution inside the mutation critical section, and bounded reclamation of
abandoned private staging. The permission and stable-default regressions were
reproduced before correction. Existing killed-install and killed-update tests now
require the next mutation to reclaim the abandoned trees while preserving retry
behavior. Additional cases cover all reserved staging locations, committed-state
preservation, active-generation case aliases, a 32-tree pass limit, invalid
pointers, and symlink/special-file substitutions, including bootstrap proxy links.

Checks ran on macOS ARM64 against the unchanged locked dependency graph:

| Compiler | Build, both binaries | Tests | Formatting | Clippy, warnings denied | CLI smoke, both binaries |
| --- | --- | --- | --- | --- | --- |
| Rust 1.85.0 | Passed | 145 passed | Passed | Passed | Passed |
| Rust 1.98.1, installed Homebrew stable release | Passed | 145 passed | Passed | Passed | Passed |

There are 94 named cases: 51 shared unit cases, 23 selection/CLI cases, 17
link/process cases, and 3 public lifecycle CLI cases. Both binary harnesses run
the shared unit suite. Formatting includes both standalone native fixtures.
The Unix-socket substitution test required running tests outside the local
execution sandbox. Shell syntax, tracked whitespace, and unchanged Cargo.lock
were also checked. Linux/macOS x86_64 execution, filesystem mount boundaries,
power-loss/storage faults, live production distribution, and independent security
review remain separate acceptance scenarios. Production endpoints and trust
remain unconfigured.

## Version 0.1.1 integrated release validation, 2026-10-03

The source release combines the packaging/native-delivery preparation and
issues #2–#4. Its dependency audit found RUSTSEC-2026-0067 and
RUSTSEC-2026-0068 in tar 0.4.44; tar is now fixed at 0.4.45, whose declared MSRV
is 1.63. The updated Cargo.lock passed cargo-audit 0.22.2 against RustSec commit
`f8dee89e1b2f2f1eaf548312df7655fe5202a302`: 1,288 advisories, 217 dependencies,
zero vulnerabilities, zero warnings, and no ignored advisories.

The integrated sources and updated lockfile passed the following on macOS ARM64:

| Compiler | Debug/release builds, both binaries | Tests | Formatting | Clippy, warnings denied | CLI and restricted-PATH smoke checks |
| --- | --- | --- | --- | --- | --- |
| Rust 1.85.0 | Passed | 145 passed | Passed | Passed | Passed |
| Rust 1.98.1, installed Homebrew stable release | Passed | 145 passed | Passed | Passed | Passed |

The 145 executions consist of 51 shared unit cases in each binary harness and
43 integration cases. Both standalone native fixtures passed formatting checks.
PR #5 also passed all six compiler/host CI jobs before merging. The release PR
and GitHub release record final integrated CI, clean-checkout source packaging,
publish dry-run, isolated installation, and registry publication results.
Production endpoints/trust and real Cargo-free distribution remain unconfigured;
this release supplies source through crates.io and GitHub.

## Environment dependency boundary validation, 2026-10-03

The adopted policy separates distribution-time Rust/Lean dependencies from
project-local Python environments and separate wheel delivery. Public manager
commands, pin/state schemas, Rust sources, and dependency versions are unchanged.
The reusable restricted-PATH guard now checks 25 Rust, Lean, Python, environment
manager, and native build-tool names. Its negative cases prove that invoking a
trapped tool still fails when the scenario swallows the tool's failure. Argument
transport, ordinary exit propagation, invalid invocation, and inherited-PATH
exclusion checks also passed.

Local validation ran on macOS ARM64 with the locked graph, offline:

| Compiler | Release build, both binaries | CLI and restricted-PATH smoke | Source package verification |
| --- | --- | --- | --- |
| Rust 1.85.0 | Passed | Passed | Passed |
| Rust 1.98.1, installed Homebrew stable release | Passed | Passed | Passed |

Both source archives contain 49 files, including the new policy, reusable guard,
and guard checks. The scripts extracted by Cargo passed their guard and native
smoke checks against the corresponding release candidates, including reading
the normalized package manifest. Shell scripts/document examples, local document
links/anchors, CI YAML and its unchanged six-job matrix, whitespace, and unchanged
Cargo.lock were checked. The prior integrated Rust unit/lint checks remain the
Rust code checkpoint; this change adds documentation, shell checks, packaging
entries, and CI wiring only.

Remote CI and other-host execution were not run here. No real complete compiler
bundle, relocated Lean kernel, Python wheel/environment compatibility, or live
production installation was validated by these fixtures. Those remain separate
upstream and production acceptance scenarios. No sibling repository, signing
key, distribution metadata, release, or registry publication was changed.

## Version 0.1.2 validation, 2026-10-03

Cargo.toml and the root Cargo.lock entry now identify qleisliup 0.1.2. Dependency
versions are unchanged. Current docs and release notes use 0.1.2; historical
validation records and the then-published 0.1.1 registry installation example were
kept separate at this preparation checkpoint. No registry upload, GitHub release,
or tag was created at that checkpoint; release execution follows separately.

Checks ran on macOS ARM64 with the locked graph, offline:

| Compiler | Debug/release builds, both binaries | Tests | Formatting | Clippy, warnings denied | CLI/runtime checks | Source package verification |
| --- | --- | --- | --- | --- | --- | --- |
| Rust 1.85.0 | Passed | 145 passed | Passed | Passed | Passed | Passed |
| Rust 1.98.1, installed Homebrew stable release | Passed | 145 passed | Passed | Passed | Passed | Passed |

Both binaries report 0.1.2. Formatting covers both standalone native fixtures;
runtime checks include the developer-tool guard's negative cases. The Unix-socket
fixture required running the full test suites outside the local execution
sandbox. Both 50-file source archives passed Cargo verification, and their
extracted runtime smoke scripts passed against the corresponding native release
candidates. Local documentation links/shell examples and the version-only
Cargo.lock change were checked. Other-host execution, remote CI, production
distribution, and real upstream bundle/Lean/Python compatibility remain pending.

## Lifecycle hardening (#7–#9), 2026-10-03

Owned home/state/staging directories now request mode 0700 explicitly. Existing
group/world-writable owned directories fail closed without automatic permission
repair, including during offline home and installed-release inspection. An
isolated child with `umask 000` exercises toolchain install/uninstall, bootstrap,
and self-update and inspects live staging permissions. Existing unsafe parents
are rejected before network access. Project pin directories and unauthenticated
local toolchain links retain their separate permission policy.

Atomic state writes use randomized exclusive temporary names and reclaim at
most 32 reserved files after scanning at most 4,096 directory entries, under the
existing mutation lock. The exact legacy PID/counter namespace is also reclaimed.
Tests kill a child between file synchronization and rename, then verify preserved
committed state, lock release, successful retry, and abandoned-file removal.
Additional tests cover cleanup limits, unrelated records, symlink/directory
substitution, and authenticated bundle files whose names resemble state
temporaries. Staged receipt writes do not reclaim bundle payload files.

TUF pointer loading and cleanup now share the canonical `state-` plus six ASCII
alphanumeric characters rule. Canonical/noncanonical pointer tests and the
existing active-generation inode/case-alias regression pass.

Checks ran against the locked graph on macOS ARM64:

| Compiler | Debug/release builds, both binaries | Tests | Formatting | Clippy, warnings denied | CLI/runtime checks | Source package verification |
| --- | --- | --- | --- | --- | --- | --- |
| Rust 1.85.0 | Passed | 173 passed | Passed | Passed | Passed | Passed, offline |
| Rust 1.98.1, installed Homebrew stable release | Passed | 173 passed | Passed | Passed | Passed | Passed, offline |

There are 108 named cases: 65 shared unit cases executed by both binary
harnesses, plus 43 integration cases. Formatting includes both standalone native
fixtures; runtime checks include guard rejection and restricted-PATH execution.
The Unix-socket fixture requires running the suites outside the local execution
sandbox. Both 50-file source packages preserve the locked dependency graph and
final Rust sources. Cargo.lock differs from 0.1.1 only in the manager's version.
The explicit include list now excludes `.DS_Store`; the earlier package checks
accepted two ignored Finder metadata files, which are absent from final packages.
Shell syntax, documentation links, CI YAML/six-job matrix, and whitespace checks
passed. Other-host execution is checked separately by CI; filesystem mount
boundaries, power-loss/storage faults, real upstream bundles, Lean/Python
compatibility, live distribution, and independent security review remain
separate acceptance scenarios. Production endpoints/trust remain unconfigured.

## Version 0.1.2 release preflight, 2026-10-03

The user separately authorized crates.io and GitHub publication of 0.1.2.
Current installation examples and release documentation now target that version;
the earlier preparation-only validation checkpoints remain historical records.
No runtime code or locked dependency version changed during this finalization.

The exact Cargo.lock passed cargo-audit 0.22.2 using the current RustSec database,
commit `ef6173cbc5c50ec8166f9a5b28f07834144373ee` (1,290 advisories): 217 dependencies,
zero vulnerabilities, zero warnings, and no ignored advisories. Publication
requires the final supported-host CI results, clean package/dry-run verification,
and a matching merged source tree. The GitHub release records those results,
the release commit, and the checksum of the published source crate.

## Version 0.1.3 preparation validation, 2026-10-07

Cargo.toml and the root Cargo.lock entry identify qleisliup 0.1.3. Current
design/publishing docs and new release notes use that version; prior release
records and the published 0.1.2 registry installation example are retained.
Runtime sources, dependency versions, and state formats are unchanged.

Checks ran on macOS ARM64 with the locked graph, offline:

| Compiler | Debug build, both binaries | Tests | Formatting | Clippy, warnings denied | CLI smoke |
| --- | --- | --- | --- | --- | --- |
| Rust 1.85.0 | Passed | 173 passed | Passed | Passed | Passed |
| Rust 1.98.1, installed Homebrew stable release | Passed | 173 passed | Passed | Passed | Passed |

Formatting includes both standalone native fixtures. The full suites ran outside
the local execution sandbox because its Unix-socket restriction rejected an
existing fixture. Both binaries report 0.1.3; whitespace checks passed.
Release builds, restricted-PATH runtime checks, package verification, dependency
audits, remote CI, and other-host execution were not rerun for this version-only
preparation. No registry upload, tag, or GitHub release was created. Production
endpoints/trust and real bundle compatibility remain separate acceptance work.

## Version 0.1.3 release preflight, 2026-10-07

The user authorized crates.io and GitHub publication of 0.1.3. The README now
states that Qleisli, Qargo, qlippy, qlifmt, and qlidoc are independent projects
without affiliation, endorsement, or sponsorship from the Rust Project or the
Rust Foundation; CHANGELOG records the notice. Current registry installation
examples target 0.1.3. Runtime sources and locked dependency versions are
unchanged. The earlier preparation-only checkpoint remains a historical record.

Publication requires the six supported compiler/host CI jobs, a current audit
of the exact dependency graph, clean source package verification and publish
dry-run, and a merged source tree matching the validated candidate. The GitHub
release records the final results, commit, and published source asset checksum.
Production distribution and trust configuration remain outside this release.

## Version 0.1.4 preparation validation, 2026-10-09

Cargo.toml and the root Cargo.lock entry identify qleisliup 0.1.4. Current
design/publishing docs and new release notes use that version; historical
release records are retained. Runtime sources, dependency versions, and state
formats are unchanged.

Checks ran on macOS ARM64 with the locked graph, offline:

| Compiler | Debug build, both binaries | Tests | Formatting | Clippy, warnings denied | CLI smoke |
| --- | --- | --- | --- | --- | --- |
| Rust 1.85.0 | Passed | 173 passed | Passed | Passed | Passed |
| Rust 1.98.1, installed Homebrew stable release | Passed | 173 passed | Passed | Passed | Passed |

Formatting includes both standalone native fixtures. Initial sandboxed test
runs rejected the existing Unix-socket fixture; both complete suites then passed
outside the local execution sandbox. Both binaries report 0.1.4. Local
documentation links, whitespace, and the version-only Cargo.lock change were
checked.

Release builds, restricted-PATH runtime checks, package verification, dependency
audits, remote CI, and other-host execution were not rerun for this version-only
preparation. No registry upload, tag, or GitHub release was created. Production
endpoints/trust and real bundle compatibility remain separate acceptance work.

## Version 0.1.4 release preflight, 2026-10-09

The user authorized crates.io and GitHub publication of 0.1.4. README now
records the maintainer's temporary suspension of qleisliup development to focus
on Qleisli itself and ends after that notice. Design docs, CHANGELOG, and
release notes reflect this decision. Optional Cargo installation, native build
prerequisites, and local proxy setup remain in the source installation guide;
the Cargo-free plan points there and historical release notes link to their
tagged READMEs. Development checks remain documented in the publishing guide.
Runtime sources and locked dependency versions are
unchanged.

In addition to the preparation checks above, Rust 1.85.0 and Homebrew stable
Rust 1.98.1 passed release builds of both binaries, the runtime guard's negative
cases, restricted-PATH native checks, and offline source package verification
on macOS ARM64. These runtime checks use local fixtures and do not establish
production distribution readiness.

The exact Cargo.lock passed cargo-audit 0.22.2 with warnings denied against
RustSec database commit `550efd3d587a29b2e2c2b21b17a440da4fede999`
(1,295 advisories): 217 dependencies, zero vulnerabilities, zero warnings,
and no ignored advisories. crates.io ownership was verified and 0.1.4 was
absent before publication.

Publication requires the six supported compiler/host CI jobs, clean source
package verification and publish dry-run, extracted-source and isolated-install
checks, and a matching merged source tree. The GitHub release records final
results, the release commit, and the published source asset checksum. Production
distribution and trust configuration remain outside this release.

## Version 0.1.5 preparation validation, 2026-10-11

README's updated independence notice includes qleisliup and qleisliup-init,
uses lowercase qargo consistently, and replaces the opening tagline. A separate
notice attributes the Rust and Cargo trademarks to the Rust Foundation.
CHANGELOG and the new release notes record these changes.

Cargo.toml and the root Cargo.lock entry identify qleisliup 0.1.5. Current
documentation and source installation examples use that version, with registry
installation explicitly conditional on publication. Prior release records are
retained. Development remains temporarily suspended while the maintainer focuses
on Qleisli itself. Runtime sources, dependency versions, and state formats are
unchanged.

Checks ran on macOS ARM64 with the locked graph, offline:

| Compiler | Debug build, both binaries | Tests | Formatting | Clippy, warnings denied | CLI smoke |
| --- | --- | --- | --- | --- | --- |
| Rust 1.85.0 | Passed | 173 passed | Passed | Passed | Passed |
| Rust 1.99.0, installed rustup stable | Passed | 173 passed | Passed | Passed | Passed |

Formatting includes both standalone native fixtures. Both binaries report
0.1.5. Initial compiler-path/cache mismatches were resolved by selecting each
complete toolchain through PATH and using fresh per-compiler output directories.
The full test suites ran outside the local execution sandbox for the existing
Unix-socket fixture. Local documentation links, whitespace, and the version-only
Cargo.lock change were checked.

Release builds, restricted-PATH runtime checks, package verification, dependency
audits, remote CI, and other-host execution were not rerun for this documentation
and version preparation. No registry upload, tag, or GitHub release was created.
Production endpoints/trust and real bundle compatibility remain separate
acceptance work.

## Version 0.1.5 release preflight, 2026-10-11

The user authorized crates.io and GitHub publication of 0.1.5. Current source
installation examples and release instructions target that version. README's
expanded independence notice and Rust/Cargo trademark attribution are recorded
in CHANGELOG and release notes; the development suspension remains in effect.
Runtime sources and locked dependency versions are unchanged. The preparation
checkpoint above remains a historical record.

The exact Cargo.lock passed cargo-audit 0.22.2 with warnings denied against
RustSec database commit `7eebec69c352c7191b1f13eb95dd510eeca5d1de`
(1,296 advisories): 217 dependencies, zero vulnerabilities, zero warnings,
and no ignored advisories. crates.io ownership was verified and 0.1.5 was
absent before publication.

Publication requires the six supported compiler/host CI jobs, native release
builds and runtime guard checks, clean source package verification and publish
dry-run, extracted-source and isolated-install checks, and a matching merged
source tree. The GitHub release records the final results, release commit,
and published source asset checksum. Production distribution and trust
configuration remain outside this release.

## Adversarial test expansion, 2026-12-08

This checkpoint adds tests only. Runtime sources, diagnostics, dependency
versions, `Cargo.lock`, and state formats are unchanged, and the product
version stays 0.1.7. No test found a defect in the manager.

New table-driven cases give `archive::extract` hand-built tar headers: all 256
entry type flags, unconfined and noncanonical names, privileged or malformed
modes, inconsistent sizes, paths that repeat or change type, and zstd frames
above the window limit. TUF fixtures cover delegated roles signing outside
their namespace, a stream that continues past its signed length, out-of-range
signed lengths, malformed signed channels and manager manifests, a rejected
snapshot that must not be persisted, root chains of 21 and 1,026 updates, and
a layout with separate role keys and a threshold of two. Transport and
datastore budgets are exercised at their exact limits. Bootstrap and
self-update cases add candidates that replace themselves during the version
probe or write diagnostics, empty and symlinked `bin` destinations, and
privileged mode bits on the managed executable.

File and process cases replace the mutation lock, state files, declarations,
the home, release trees, and tools with symlinks, FIFOs, sockets, and
directories. Each FIFO case runs under a 20-second limit so that a blocking
open fails the test; removing `O_NONBLOCK` from the bounded read was confirmed
to fail that way and was then restored. Ancestor declarations are pinned to
select only an installed exact release and to be named by `show` and by the
missing-release diagnostic. An unset, empty, or relative `HOME` never becomes a
manager home.

Deterministic mutation tests use an in-tree xorshift64* generator with fixed
seeds, no environment switch, and no new dependency. They cover archives (400
header-level and 200 compressed-byte rounds), release manifests (50,000),
repository declarations (50,000), versions, selectors, and release directory
names (100,000), relative paths (100,000), generated staging names (50,000),
linked manifests (20,000), the four home state files (4,000 each), indexed
identity records (3,000 per kind), and installed receipts and manifests. Each
asserts an invariant rather than a fixed outcome: no panic, nothing created
outside the staging tree, no link or special file, and any accepted record
still canonical and bound to its own version, host, and artifact.

Checks ran against the locked graph on macOS ARM64:

| Compiler | Debug build, both binaries | Tests | Formatting | Clippy, warnings denied | CLI smoke |
| --- | --- | --- | --- | --- | --- |
| Rust 1.85.0 | Passed | 279 passed | Passed | Passed | Passed |
| Rust 1.99.1 | Passed | 279 passed | Passed | Passed | Passed |
| Rust 1.100.1, rustup stable | Passed | 279 passed | Passed | Passed | Passed |

There are 168 named cases: 114 shared unit cases executed by both binary
harnesses, plus 54 integration cases. One unit case in each harness is the
ignored upstream-pair qualification, and one integration case is Linux-only.
The previous totals were 74 and 45. Each unit harness takes 47 to 57 seconds
on this host, against about 45 before. Formatting includes both standalone
native fixtures.

Each toolchain was selected by placing its `bin` directory first in `PATH`.
An earlier pass in this checkpoint used `rustup run`, which on this host still
resolved Homebrew's Rust 1.100.1 compiler and Clippy; those results are not
counted. `git diff --check`, an unchanged `Cargo.lock`, and identical
`AGENTS.md` and `CLAUDE.md` were confirmed.

Release builds, restricted-PATH runtime checks, package verification, and a
dependency audit were not rerun for this tests-only change. Linux x86_64 musl
and macOS x86_64 are checked by CI, not locally; the new cases create FIFOs
with the host `mkfifo` command. Coverage-guided fuzzing, fault injection below
the filesystem API, and independent security review remain separate work.
Production endpoints and trust remain unconfigured.

## Security hardening, 2026-12-08

This checkpoint changes behavior in three places and updates the specification
with them. Dependency versions, `Cargo.lock`, and state formats are unchanged,
and the product version stays 0.1.7.

Managed directories must be owned by the effective user or by root, in addition
to the existing rule against group or world write permission. The check is in
the one function that every home, state, staging, release, and cleanup path
already calls, so inspection and lifecycle operations apply it alike. Project
pin directories and linked toolchains keep their separate policy. A manager run
as root now rejects a home that another user owns; that consequence was
accepted with the change. An unprivileged test cannot create a directory that
another user owns, so the test passes the effective user ID to the ownership
check directly and also confirms that a root-owned system directory is
accepted. Rejection of a real foreign-owned home was not exercised.

A metadata refresh is bounded to 120 seconds and each target read to 60 seconds
plus one second per 32 KiB of signed length. An expired deadline fails the
operation and takes no metadata checkpoint, because tough writes its datastore
without atomic replacement and a started write can outlive the cancelled
request. Tests stall the fixture transport before a response, inside a body,
and after tough has stored newer authenticated metadata, under a 300 ms
deadline. They confirm that the committed generation, the installed release,
and the absence of a private working copy are preserved, and that a retry in
the same process succeeds, which also shows the mutation lock was released.
The defaults were not measured against a real endpoint; none exists.

Release builds enable arithmetic overflow checks for the whole dependency
graph, matching the debug profile that the tests already run under.

Each new test was run once against the code with its defense removed and
failed: without the ownership comparison, with the deadlines ignored, and with
a checkpoint taken on expiry. The sources were then restored.

Checks ran against the locked graph on macOS ARM64, each toolchain selected by
placing its `bin` directory first in `PATH`:

| Compiler | Debug/release builds, both binaries | Tests | Formatting | Clippy, warnings denied | CLI/runtime checks | Source package verification |
| --- | --- | --- | --- | --- | --- | --- |
| Rust 1.85.0 | Passed | 287 passed | Passed | Passed | Passed | Not run |
| Rust 1.99.1 | Passed | 287 passed | Passed | Passed | Passed | Passed, offline |
| Rust 1.100.1, rustup stable | Passed | 287 passed | Passed | Passed | Passed | Not run |

There are 172 named cases: 118 shared unit cases executed by both binary
harnesses, plus 54 integration cases. Formatting includes both standalone
native fixtures; runtime checks include guard rejection and restricted-PATH
execution of the release binaries. The 60-file source package was verified
from the working tree before the change was committed. On the 1.99.1 and stable
toolchains the bundled `rust-objcopy` could not load its LLVM library, so Cargo
warned that debug information was not stripped; the release binaries were
built and passed their checks.

Linux x86_64 musl and macOS x86_64 are checked by CI, not locally. A dependency
audit was not rerun, since the locked graph is unchanged. Behavior under a real
slow network, ownership rejection as root or in a container with mismatched
user IDs, and independent security review remain separate work. Production
endpoints and trust remain unconfigured.

## Threat model and production trust plan, 2026-12-08

This checkpoint adds documentation. `docs/threat-model.md` states the assets,
trust boundaries, and adversaries, and maps each attack class to its defense,
its implementation, and the tests that hold it in place. It also lists
non-goals and accepted risks. `docs/production-trust.md` turns the production
prerequisites below into an activation gate with a proposed role layout,
rotation and recovery responses, a client activation checklist, and the options
for verifying the first `qleisliup-init` download. It proposes values for
review and approves none. No key, metadata, endpoint, or release was created,
and `Source::official()` still fails closed.

The specification and the Cargo-free plan link to both documents, and
`AGENTS.md` and `CLAUDE.md` gain one identical line pointing to the threat
model. No runtime source changed; the spelling of one test comment and one
earlier record was corrected.

Checks performed: each of the 74 test names the threat model cites was matched
to a function under `src` or `tests`; relative links in the changed documents
resolve; `AGENTS.md` and `CLAUDE.md` are identical at 80 lines and 4,386 bytes;
formatting passed on Rust 1.85.0, 1.99.1, and 1.100.1; and the
`local_selection` suite, which holds the corrected comment, passed its 29 cases
on Rust 1.99.1. The statements about tough 0.24.0 (the URL schemes its default
transport accepts, its default timeouts and tries, and the absence of a
redirect setting) were read from the locked source. The full suites were not
rerun for this documentation change.

After a separate confirmation for each change, immutable releases and required
full commit-SHA pinning for Actions were enabled in the repository settings on
2026-12-08. Both values were read back through the GitHub API. The publishing
guide gains the draft, attach, check, publish order that immutable releases
require. The `gh` options it names were read from the help of gh 2.106.1. No
tag or release was created, so the order itself is unexercised, and release
0.1.7 reports that it is not immutable. In a CI run started after the pinning
change, the guideline job passed with its pinned checkout step. The compiler
and host jobs of that run had not concluded when this record was written, and
CodeQL default setup was not observed under the new policy.

The proposed thresholds, expiry intervals, and deadline defaults are untested
against any real repository. Naming custodians, choosing the first-executable
verification method, deciding on a revocation channel, staging acceptance, and
independent review remain open decisions recorded in the plan.

## Supply-chain follow-up, 2026-12-09

This checkpoint completes the items that the security work of 2026-12-08 set
aside: a dependency audit, a security policy, a Dependabot configuration,
workflow hardening, and signed release tags. It also closes two checks that
the earlier records left open.

A preview of `Cargo.lock` against RustSec data, read through the OSV API, and
against the crates.io index found three advisories published on 2026-12-06 for
the pinned `serde_json` 1.0.145: RUSTSEC-2026-0649, RUSTSEC-2026-0650, and
RUSTSEC-2026-0659. No Dependabot alert was open for them. The pin moves to
1.0.157, which fixes all three. The lockfile drops `ryu` 1.0.23 and adds `zmij`
1.0.23, which is MIT licensed and declares Rust 1.71. The locked 1.0.145 source
compiles the `RawValue` paths of the first two advisories only under the
`raw_value` feature, and the locked graph enables only `default` and `std`.
qleisliup, tough, and olpc-cjson are the only crates that use `serde_json`
here, and a search of their sources found no map with a boolean key, which the
third advisory needs. After the update the same preview reported no advisory
and no yanked version among the 215 registry packages.

`deny.toml` and `.github/workflows/audit.yml` add the audit. It runs weekly, on
each change to the dependency files, and on demand, and it is not a required
check. It uses cargo-deny-action 2.1.5 by commit SHA, which runs cargo-deny
0.22.2, and checks advisories, yanked versions, licenses, and sources.
`.github/dependabot.yml` asks for monthly updates of the pinned Actions only.
`SECURITY.md` directs reports to GitHub private vulnerability reporting, which
was already enabled. The build job's checkout no longer persists the workflow
token, and `scripts/check_ownership.sh` runs the owner rule in CI against real
foreign and root ownership. The publishing guide now starts the release order
with a signed tag, and the threat model gains the dependency and build-input
adversary with three accepted risks.

Checks performed on macOS ARM64: Rust 1.85.0, 1.99.1, and 1.100.1 each passed
the locked build, 287 regular test executions, formatting, Clippy with warnings
denied, the CLI smoke check, the release build, the runtime guard, and the
Cargo-free check, and each compiled `serde_json` 1.0.157. Rust 1.99.1 verified
the source package, which now holds 63 files. The `rust-objcopy` warning
recorded on 2026-12-08 recurred on 1.99.1 and 1.100.1. The license expression
of each of the 216 packages in `cargo metadata` is satisfiable from the six
allowed licenses, and every dependency comes from crates.io.

The owner rule was observed with real ownership on this host: `qleisliup list`
and `show` rejected a mode-0755 directory owned by `daemon` with the ownership
diagnostic and accepted a root-owned one. The new script was run against a
stand-in manager and a stand-in `sudo`: it passed when the rule held and failed
when every owner was accepted or when the home was written. The tag commands
were rehearsed in a throwaway repository with a throwaway SSH key on Git
2.56.1: `git tag -s` created a signed annotated tag, and `git tag -v` failed
without an allowed-signers file, failed for an unsigned lightweight tag, and
succeeded once the key was listed. The repository and the key were deleted.

CodeQL default setup, which the record of 2026-12-08 had not observed under
required SHA pinning, has since completed analyses of the Rust and workflow
sources on `main` without error. Private vulnerability reporting, Dependabot
alerts and security updates, and secret scanning with push protection were
read back through the GitHub API as enabled.

Not performed: cargo-deny was not run on this host, so the pull request's CI
is its first run, and the preview above is a different tool. The ownership
script has not run with real `sudo`; CI is the first place where a manager run
as root meets a user-owned home. How Dependabot treats the new configuration
file is unobserved. No signing key is configured, no tag was signed, and the
release order remains unexercised. Linux x86_64 musl and macOS x86_64 are
covered by CI only.

## Source guide smoke command (#25), 2026-12-09

The local-toolchain quickstart in the source installation guide ended with
`qli +dev --version`. Qleisli 0.3.1 has no such flag: the proxy launched the
compiler correctly, and the compiler rejected the argument. The quickstart now
ends with `qli +dev --help`. Only documentation changed. Manager behavior, the
`qleisliup --version` checks, and the formal-pair walkthrough are as before.

Checks performed on macOS ARM64 with the qleisliup 0.1.7 debug build, an
isolated home, a proxy symlink named `qli`, and a local link to the Qleisli
0.3.1 compiler kept from the 0.1.7 pair qualification. Cargo records that
compiler as installed from the unpacked `qleisli` 0.3.1 crate, and the SHA-256
of the crate file matched the stored upstream `SHA256SUMS`. `qli +dev --version`
exited with status 2, an empty stdout, and usage on stderr. `qli +dev --help`
exited with status 0, usage on stdout, and an empty stderr. The compiler gave
the same two results when invoked directly. `git diff --check` passed,
`AGENTS.md` and `CLAUDE.md` stayed identical, and the relative links in the
changed files resolved.

Not performed: the issue reports Linux x86_64, which was not rerun here. The
quickstart's links in the Cargo `bin` directory were not created; a scratch
proxy directory stood in for it. No Rust source changed, so the Rust checks
were not rerun.

## Missing proxy notice (#24), 2026-12-09

Self update replaces only the manager. A bin that an older manager bootstrapped
therefore keeps lacking the proxy names added since, and the update said
nothing about it: `qleisliup which qlilint` resolved the installed tool while
the managed bin had no `qlilint` link. After a successful self update,
including a same-version one, the manager now writes a note to stderr that
names each of its nine proxy names with no entry in the managed bin and the
command that adds one. It creates no link, leaves any existing entry alone, and
keeps the ownership marker. No defense changed, so the threat model is as
before.

The manager that performs the update writes the note. The published 0.1.6
manager cannot print it while it updates itself. A manager with this behavior
reports on its next self update.

The regression rewrites a bootstrapped fixture home into what 0.1.6 published:
the ownership marker with the bytes 0.1.6 wrote, eight proxy links, and the
manager identity in the legacy `identities.json`. The TUF datastore and the
channel history still come from the current implementation.
`self_update_names_missing_proxies_and_preserves_a_schema_2_layout` updates
that home twice, the second time at the same version. Each time it finds the
note for `qlilint`, a bin whose only changed entry is the manager, and an
unchanged legacy ledger. It then adds the link by hand, finds no note, and
updates again under the schema 2 marker.
`self_update_neither_reports_nor_replaces_an_existing_command_at_a_proxy_name`
occupies the name with a file, a dangling symlink, and a directory. The schema 1
regression now expects the note for `qlirgo`, `qlinties`, and `qlilint`, and
bootstrap expects none. The public CLI test rejects a note on any failed
command.

Checks performed on macOS ARM64: Rust 1.85.0, 1.99.1, and 1.100.1 each passed
the locked build, 291 regular test executions, formatting, Clippy with warnings
denied, the CLI smoke check, the release build, the runtime guard, and the
Cargo-free check. Rust 1.99.1 verified the source package, which still holds
63 files. The `rust-objcopy` warning recorded on 2026-12-08 recurred on 1.99.1
and 1.100.1.

The opt-in pair qualification ran on Rust 1.99.1 against the 1.99.1 release
build of this change. The kernel and the four qlirgo executables came from the
published macOS ARM64 archives of Qleisli and qlirgo 0.3.1. The SHA-256 of each
archive matched the stored `SHA256SUMS` and the digest that GitHub reports for
the release asset, and each executable matched its archive member. The compiler
was built locally from the published `qleisli` 0.3.1 crate, whose SHA-256
matched in the same two ways. The test started from the 0.1.6 layout above,
installed and selected the pair, and updated the fixture manager to the
candidate. It found the note for `qlilint`, no `qlilint` entry, the unchanged
marker, and `which qlilint` from the candidate resolving the installed
executable. After the link was added by hand, direct and proxied JSON matched
for `qleisli check`, `qlirgo check`, `qlirgo lint`, and `qlilint` on a nonempty
qrate, with developer tools trapped on PATH and no further request.

Not performed: no test reaches the lines of the CLI that write the note after
the success line, because the production source is unconfigured and
`self update` fails closed before them. They were read, not executed. The
fixture's 0.1.6 manager is a stand-in that reports that version, so no update
was performed by the published 0.1.6 executable. Linux x86_64 musl and macOS
x86_64 are covered by CI only, and the qualification on Linux x86_64 that the
issue describes was not rerun.

## Version 0.1.8 preparation validation, 2026-12-09

Cargo.toml and the root Cargo.lock entry identify qleisliup 0.1.8. README, the
specification, this plan, the publishing guide, and the source installation
guide use that version, with registry installation explicitly conditional on
publication. CHANGELOG turns its unreleased section into the 0.1.8 record, and
new release notes summarize it. Prior release records and historical version
examples are retained. Development remains temporarily suspended while the
maintainer focuses on Qleisli itself. Apart from the label of the opt-in
qualification test, this preparation changes no Rust source, dependency
version, or state format.

Checks performed on macOS ARM64 with the locked graph: Rust 1.85.0, 1.99.1, and
1.100.1 each passed the build, 291 regular test executions, formatting
including both native fixtures, Clippy with warnings denied, the CLI smoke
check, the release build, the runtime guard, and the Cargo-free check. The
debug and release executables report 0.1.8. Rust 1.99.1 listed and verified the
source package from the uncommitted tree. It holds 64 files: the 0.1.8 release
notes are the addition. The `rust-objcopy` warning recorded on 2026-12-08
recurred on 1.99.1 and 1.100.1.

The opt-in pair qualification passed on Rust 1.99.1 against the 1.99.1 release
build of 0.1.8. Its inputs are the ones recorded above for #24. The stored
macOS ARM64 archives of the Qleisli kernel and of qlirgo 0.3.1, and the stored
`qleisli` 0.3.1 crate, matched the stored `SHA256SUMS` again, and the kernel
and the four qlirgo executables matched their archive members. The compiler is
the local build kept from that qualification. It was not rebuilt.

A preview of `Cargo.lock` against RustSec data, read through the OSV API, and
against the crates.io index found no advisory and no yanked version among the
215 registry packages. It is not the audit that the publishing guide requires.

Not performed: `cargo audit`, the dependency audit workflow for the release
commit, `cargo publish --dry-run`, package verification from a clean release
commit, and the extracted-source and isolated-install checks belong to the
release preflight. They wait for the merged commit. Linux x86_64 musl and macOS
x86_64 are covered by CI only.

The maintainer created an ed25519 SSH signing key on 2026-12-09 and registered
it on GitHub as a signing key. The registered key equals the local public key,
and this checkout is configured to sign with it and to verify against an
allowed-signers file that names it. The key needs the maintainer's passphrase.
With the same configuration, the maintainer signed a throwaway tag in a scratch
repository, and `git tag -v` reported a good signature from that key. No
release tag has been signed, and how GitHub marks a pushed tag is unobserved,
so the signed-tag step of the release order is still unexercised. No tag,
GitHub release, or registry upload was created, and this record authorizes
none.

## Version 0.1.8 release, 2026-12-09

The maintainer authorized the release. The release commit is
`dc8a0f8a828b64a62b943c9b597b5178c8cb3763`, the merge of the preparation
above. All six host and compiler jobs, the guideline check, the dependency
audit workflow, and CodeQL passed on it.

Preflight on macOS ARM64, from a clean checkout of that commit: Rust 1.99.1 and
1.85.0 each passed the frozen build, 291 regular test executions, formatting,
Clippy with warnings denied, the CLI smoke check, the release build, the
runtime guard, and the Cargo-free check. Rust 1.99.1 listed and verified the
package of 64 files, and `cargo publish --dry-run` left the archive unchanged
byte for byte. The extracted source passed the same tests and checks, and an
isolated `cargo install` produced both executables, which report 0.1.8.
cargo-audit 0.23.0 with warnings denied reported nothing for the 216 locked
dependencies against RustSec database commit
`94bf588e60c2b4779286058de56a44d65725d6ec` (1,630 advisories).

crates.io lists 0.1.8 with the size and the SHA-256 of that archive,
`dbe675dce923e05f8665f86b1165e5fba61b032490032d1b162077be1d8112cc`.

The release order of the publishing guide ran in full for the first time. The
maintainer signed the tag with the SSH key recorded above. Before the push,
`git tag -v` reported a good signature and the tag named the release commit.
GitHub reports the tag as verified. The release was created as a draft with
the archive and `SHA256SUMS`. Both assets were downloaded from the draft and
matched the local files byte for byte, and the draft was then published.
GitHub reports the release as immutable. `gh release verify` succeeded for
the release, and `gh release verify-asset` for each asset.

One step of the guide did not check what it described. The `targetCommitish`
field of the draft held the branch name `main`, not the release commit. The
guide now reads the tagged commit from the remote. The threat model now
states that the 0.1.8 tag is signed and that no setting enforces signing.

Not performed: the pair qualification was not rerun on the release commit. It
ran on the preparation tree, whose Rust sources equal the release commit.
Stable Rust was not part of the preflight. Nobody tried to change the
published release, so the immutability that GitHub reports was read, not
tested.

## Production prerequisites and release boundary

Operational release readiness requires completion of Stages 1–4 and independent
review of distribution/security behavior. Production deployment additionally
requires named signing-key custodians, role thresholds, expiration/refresh
schedules, an initial root ceremony, retained root-rotation history, immutable
target storage, fixed metadata/target endpoints, and an out-of-band bootstrap
verification method. These require a separate production configuration task;
missing configuration must fail closed rather than silently use fixtures.

Validate Cargo-free bundles on macOS ARM64/x86_64 and Linux x86_64 musl, including
CPU identity, linkage, the real qlirgo checker binding, and install/exec behavior.
Plan Windows and Linux ARM64 only in a later scope. A source build or a receipt
does not establish distribution readiness or a mathematical guarantee.

Record checks actually performed separately from these future acceptance cases.
Packaging, tagging, pushing, and public publication are distinct operations.
This implementation plan neither creates a release nor authorizes publication.
