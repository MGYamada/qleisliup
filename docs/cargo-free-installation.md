# Cargo-free Qleisli installation and version management

## Goal and current boundary

The intended user experience is native toolchain installation and version
management through qleisliup, analogous to a compiler toolchain manager. A user
obtains a verified `qleisliup-init`, installs a prebuilt distribution, and selects
an exact Qleisli version. Rust and Cargo remain implementation build tools;
end users need neither them nor Lean, Lake, Python, a C/C++ compiler, or CMake
for the native CLI. Python connections use separately distributed wheels and
project-local environments. The [environment dependency policy](environment-dependencies.md)
defines fixed build inputs, native Lean delivery gates, Python locks, and
explicit handoff of the selected compiler.

**This production installation path is not available yet.** The manager already
implements TUF verification, transactional installation, exact selection, Unix
proxies, and managed self-update. `Source::official()` currently rejects requests
because production endpoints and the initial trusted root are absent. Publishing
the Rust source package to crates.io does not remove this missing configuration.

Existing valid exact installations and local links work offline. The source
installation described in the [source installation guide](source-installation.md)
is an optional developer path.
qleisliup never invokes Cargo to install or build Qleisli as a fallback.

## Intended user flow

After verified native bootstrap acquisition and production activation, the
workflow will use the existing CLI below. The exact versions are illustrative;
they are not announcements of available or compatible distributions.

```sh
./qleisliup-init
# Add the printed manager bin directory to PATH.
qleisliup install stable
qleisliup default stable
qleisliup show
qli --help

# Install a second exact release and select it for this repository.
qleisliup install 0.4.0
qleisliup pin 0.4.0
qleisliup sync
qleisliup which

# Select a separately installed version for one invocation.
qleisliup install 0.3.0
qli +0.3.0 --help

# Refresh the available stable distribution, then explicitly change the default.
qleisliup install stable
qleisliup default stable
qleisliup self update
```

Bootstrap creates the manager and nine proxies but installs no toolchain. An
install never changes the default; `default stable` resolves the locally observed
stable version and stores that exact identity. A repository pin takes precedence
over the global default, and changing the default does not rewrite that pin.
`self update` updates only the bootstrap-owned manager and names the proxy links
that its bin lacks, without creating them. Selection and proxy execution stay
offline, and a missing toolchain never triggers an implicit build or download.
Users can retain several installed versions simultaneously.

## Deliverables and ownership

| Deliverable | Required preparation | Current status |
| --- | --- | --- |
| Native bootstrap and manager | Release-mode binaries for macOS ARM64/x86_64 and Linux x86_64 musl; native execution/linkage checks | Both executables build; local runtime checks and CI candidate builds are available. No public bootstrap artifact is supplied here. |
| Exact Qleisli distribution | Native compiler and kernel, matching stdlib identity, qlirgo and its auxiliary executables, truthful checker/verifier bindings, LICENSE and NOTICE | Schema 3 supports Qleisli and qlirgo 0.3.1 with `qlilint`. Schema 2 preserves the Qleisli 0.3.0 and qlirgo 0.2.0 inventory. Production bundle and supported-host acceptance remain pending. |
| Initial bootstrap authenticity | A documented verification method for the first downloaded native executable | Pending; a checksum fetched with an otherwise unverified executable is not a new trust authority. |
| Production TUF repository | Owned metadata/target endpoints, approved initial public root, role custodians/thresholds, expiry and rotation procedures | Unconfigured. Test roots must never be used. |
| Clean-machine acceptance | Actual install, switch, pin, proxy, and update workflows without Rust, Lean, Python, or native build tools | Local fixture checks exist; real distribution acceptance remains pending. |
| Native Lean kernel | Compatible upstream release, complete runtime files, relocated native execution, truthful verifier arrangement | Pending upstream gates; installing a kernel does not transfer acceptance authority. |
| Python connections | Separate wheel/PyPI delivery, fixed Python and package locks, explicit absolute compiler path, compatibility CI | Separate upstream work; not installed or authenticated by qleisliup. |

The [complete bundle format](specification.md#distribution-and-internal-manifests)
binds separately released components to one authenticated distribution. Record
qlirgo's actual linked Qleisli release alongside the standalone compiler
version. The current pair aligns both with Qleisli 0.3.1 and uses the matching
native kernel. Production bundle assembly and trust setup are separate steps.

The published Qleisli 0.3.1 native kernel archives target macOS ARM64 and
Linux x86_64 GNU. Coverage for macOS x86_64 and the Linux x86_64 musl
distribution still requires compatible native kernel builds and validation.
[Qleisli 0.3.1 release assets](https://github.com/MGYamada/Qleisli/releases/tag/v0.3.1)

Native binaries must be produced and exercised on the three initial hosts.
Linux distribution binaries use static musl linkage; macOS binaries must use the
declared deployment target and only supported runtime dependencies. File format
or successful Rust compilation alone is insufficient evidence. Windows and
Linux ARM64 remain deferred.

## Proposed distribution layout

Use stable HTTPS metadata and target prefixes backed by retained object storage.
The client needs fixed URLs, not a search for the latest GitHub release. The
following are logical paths from the existing contract; no real origin or
production object is created by this plan:

| Area | Logical contents | Publication rule |
| --- | --- | --- |
| Metadata prefix | Numbered roots, timestamp, snapshot, targets and delegated roles | Retain every root needed for sequential rotation; enforce expiry and consistent snapshots. |
| Target prefix: toolchains | `releases/<version>/manifest.json` and `releases/<version>/<host>.tar.zst` | Each exact identity is immutable. Stage and validate all declared hosts before promoting the channel. |
| Target prefix: manager | `qleisliup/<version>/manifest.json` and `qleisliup/<version>/<host>/qleisliup` | Independent manager versioning and immutable targets. |
| Target prefix: channels | `channels/stable.json` and `channels/qleisliup-stable.json` | Authenticate each change with TUF; toolchain and manager promotion are independent. |
| Initial bootstrap delivery | Host-specific native `qleisliup-init` and its verification material | Verify the first executable through a separately documented release identity before execution. |

Maintain offline root keys with a reviewed quorum. Separate toolchain and
manager release signing authority from the online timestamp/snapshot refresh
service. Named custodians, actual thresholds, expiry intervals, storage access,
and the first public root must be approved before activation; this preparation
does not assign them or generate keys. Release promotion must publish the signed
snapshot and timestamp only after the referenced immutable targets and metadata
are present. Rehearse rotation and recovery against retained metadata first.

The first bootstrap executable must embed the approved initial public root and
fixed endpoints in a reviewed build. Its download may be hosted separately from
TUF, but its verification identity must be established independently of the
downloaded bytes. An unsigned download script or a checksum beside a binary does
not replace that initial verification. The exact verification method remains an
activation decision; do not advertise a runnable download command until it exists.

Keep `Source::official()` closed until the approved public configuration and
live repository pass acceptance. Do not add an end-user endpoint/root override
or a Cargo fallback to make an unconfigured client appear operational.

The [production trust plan](production-trust.md) turns these conditions into an
activation gate with proposed values, a client checklist, and the options for
verifying the first executable. The [threat model](threat-model.md) states what
they defend against.

## Preparation available in this repository

Maintainers can build and inspect the native manager candidates:

```sh
cargo fetch --locked
cargo build --release --frozen --bins
sh scripts/check_runtime_guard.sh
sh scripts/check_cargo_free.sh target/release/qleisliup
```

The check runs the existing CLI smoke harness through
`scripts/without_developer_tools.sh` with a restricted PATH. Common Rust, Lean,
Python, package/environment manager, and C/C++ build-tool names log invocation
and fail, even when the scenario ignores their exit status. The separate guard
check verifies these rejections and exclusion of inherited PATH entries.
The harness verifies help/version, local registration and compiler proxies,
and truthful rejection of requests that lack production configuration. It uses a small shell fixture
for the selected compiler. It does not exercise real Qleisli semantics, provide
production authentication, or prove successful network installation. This is a
PATH dependency check, not a sandbox for absolute executable paths or networking.
The helper can also run a separately prepared native bundle scenario; see the
[validation boundary](environment-dependencies.md#validation-and-delivery-order).

CI builds and checks release candidates on its existing compiler/host matrix.
It does not publish them. The check script and design documents are included in
the crates.io source package so the same checks can run from an extracted source
archive. Release uploads, signing ceremonies, and production metadata are
separate operations.

## Production acceptance scenarios

These are planned acceptance checks, not completed results:

1. On each clean supported host with no Rust/Lean/Python or C/C++ build tools, verify
   the native bootstrap out of band and install the managed manager/proxies.
2. Authenticate and install two real exact toolchain releases. Verify actual
   compiler and qlirgo behavior, embedded resources, and the linked checker
   identity without a build, source checkout, or developer-tool invocation.
3. Change the exact default, apply a repository pin, use a leading selector,
   and run `sync` from a fresh repository. Check precedence and that installation
   never changes the default or another repository's pin.
4. Disconnect the network. Run both compiler aliases and qlirgo through the
   existing selection; inspect list/show/which without a metadata refresh.
5. Reconnect, install a newer stable distribution, and update the owned manager.
   Check that old exact releases, pins, and the default remain intact until
   explicitly changed, and that partial downloads do not replace working state.
6. Reject invalid/expired metadata, changed release identities, unsupported
   hosts, and incompatible binaries. Exercise key rotation and old-client
   recovery with the actual release infrastructure.
7. For a release with a supported native Lean kernel, execute after relocation
   without the build checkout/caches. Check explicit kernel selection against a
   conflicting PATH and fail on a missing, rejecting, or incompatible kernel.
8. In the separate Python compatibility CI, reproduce two isolated locked
   environments, bind each to the intended exact compiler, and execute offline
   after preparation. Missing optional native wheels must not trigger source
   builds. Unsupported combinations must remain visibly unsupported.

Record host/linkage evidence and observed results before advertising this path
as available. Initial trust and metadata expiry cannot be bypassed to turn the
current fixture implementation into a public installer.
