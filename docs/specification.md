# qleisliup 0.1.8 specification

## Status and responsibility

Development is temporarily suspended at version 0.1.8 while the maintainer
focuses on developing Qleisli itself.

This is the adopted design contract for the first operational manager. **Stages
1–4 implement offline local selection/inspection, exact defaults and pins, local
links, Unix proxies, TUF authentication, transactional installation/removal,
bootstrap, and manager self-update.**
Production distribution endpoints and the initial trusted root are unconfigured;
new installs, bootstrap, and manager refreshes fail closed.
Version 0.1.8 contains both executables in one source package for crates.io.
Cargo installation does not create proxies or bootstrap ownership. Registry
publication does not configure or authenticate production toolchain distribution.
Schema 3 supports the Qleisli 0.3.1 and qlirgo 0.3.1 pair with `qlilint`.
Schema 2 supports the Qleisli 0.3.0 and qlirgo 0.2.0 pair with `qlinties`.
Upstream publishes these components separately. qleisliup distribution and
production trust remain pending.

qleisliup manages the installation, selection, inspection, and removal of Qleisli
toolchains. It authenticates distribution bytes and manages its own executable.
It does not interpret Qleisli semantics, resolve qrates, build source checkouts,
or certify compiler transformations, verifier correctness, or mathematical proofs.

| Project | Responsibility |
| --- | --- |
| Qleisli | Language implementation, stdlib, and verification authority |
| qleisliup | Toolchain lifecycle and authenticated distribution |
| qlirgo | Qrate lifecycle and its own checking/tool orchestration |
| qrate | Qleisli package unit |

The end-user distribution goal is native bootstrap and prebuilt toolchains on
a machine without Rust, Cargo, Lean, Lake, Python, a C/C++ compiler, or CMake.
Cargo is permitted in maintainer builds and optional source installations,
never as a subprocess of manager installation, selection, proxy execution,
or update. A crates.io
release is an additional source distribution channel, not completion of this
goal. The [Cargo-free installation plan](cargo-free-installation.md) tracks the
remaining native artifact and production trust work separately from implemented
manager operations.

Separate repositories and product versions permit a jointly tested distribution.
Qlirgo 0.3.1 links the Qleisli 0.3.1 frontend and embedded stdlib. The previous
qlirgo 0.2.0 pair links Qleisli 0.3.0. Nonempty
checking uses the compatible native Qleisli kernel. The selected standalone
compiler is a separate executable. The manager supplies the kernel path from
the selected toolchain and leaves acceptance to Qleisli. Schema 1 continues to
describe existing qargo bundles and their linked checker.

Components, profiles, cross-target installation, persistent directory overrides,
beta/nightly channels, a registry, and automatic package resolution are excluded.
Initial distribution hosts are `aarch64-apple-darwin`, `x86_64-apple-darwin`, and
`x86_64-unknown-linux-musl`. Linux x86_64 selects the static musl distribution;
it does not select an archive from the Rust compiler's build target alone.
Windows and Linux ARM64 are deferred.

## Host environment boundary

The native distribution resolves Rust and Lean implementation dependencies at
build time. A supported Lean kernel includes its required non-system runtime
libraries and data; its use must not install Lean/Mathlib or rebuild proofs.
Its declared verification arrangement remains truthful, and bundling it does
not transfer acceptance authority or establish mathematical correctness.

Python connections are separate wheel/PyPI distributions used in project-local
environments. Their interpreters, wheels, and dependency locks are outside the
manager's TUF authentication and lifecycle. Official samples will fix Python,
wheel, and dependency identities, prepare them explicitly with uv, and pass the
absolute compiler from offline `which qleisli` to the existing upstream Python
interface. Actual compatible bundles and Python sample/CI delivery remain
upstream acceptance work, not implemented manager features.

qleisliup adds no Rust/Lean/Python installer, package resolver, language proxy,
cross-language lockfile, or qlirgo integration library. Selected tools retain
their own contracts; the proxy does not sandbox arbitrary local toolchains or
rewrite their environment beyond the documented selection/PATH propagation.
See [environment dependencies](environment-dependencies.md) for the adopted
build/runtime separation, fixed Python workflow, and acceptance requirements.

## Current executable

The binary accepts no arguments, `--help`, or `-h` to print help, and `--version`
or `-V` to print `qleisliup <Cargo package version>`. Each flag must appear alone.
Manager help/version need no home or working-directory lookup. The manager also
implements `list`, `[+selector] show`, `[+selector] which [tool]`,
`default <exact-version|stable>`, `pin <exact-version>`, `toolchain link/unlink`,
`install <exact-version|stable>`, `uninstall <exact-version>`, `[+selector] sync`,
and `self update`. The same Cargo package builds `qleisliup-init` with the shared
private core, without a public Rust library. Cargo run defaults to qleisliup.
Bootstrap accepts no arguments to install, or an isolated help/version flag.
Its executable identity is selected by the Cargo binary name, so renaming it
does not turn it into a manager/proxy.
Invoking a symlink named `qli`, `qleisli`, `qlirgo`, `qlinties`, `qlilint`,
`qlifmt`, `qlidoc`, `qargo`, or `qlippy` dispatches that tool, including its help/version
flags, through the selected toolchain.

Success is exit status 0; operational failures use 1; invalid CLI syntax and
unsupported arguments use 2. Diagnostics go to stderr. Stable selection
requires local authenticated history and an installed exact release. Only explicit
install/sync, bootstrap, and self update may refresh metadata or download; proxy
dispatch and inspection stay offline, and selected tools retain their upstream
behavior. The package uses fixed parsing/filesystem/process/TUF/archive dependencies;
the original help/version-only scaffold used the standard library alone.

## Exact identities and repository declarations

A release identity is the exact SemVer string and distribution host. SemVer
means a complete `MAJOR.MINOR.PATCH`, optionally with valid prerelease and build
metadata. Ranges, shortened versions, a `v` prefix, and surrounding whitespace
are invalid. Build metadata remains part of the identity even though SemVer
precedence ignores it. Qleisli and stdlib must have identical version strings.
Qlirgo and legacy qargo each have an independent exact version fixed by the distribution.

The user-maintained declaration is `qleisli-toolchain.toml`:

```toml
[toolchain]
version = "0.4.0"
```

Its only supported setting is the string `[toolchain].version`; malformed TOML,
missing/non-string values, and unknown settings fail explicitly. Symlink or
special-file declarations are rejected. `stable`,
`^0.4`, `>=0.4`, and `dev` are invalid here. This file selects the language
distribution; Qargo.toml declares qrate information, including its edition.
Neither file substitutes for the other.

Published release bytes are immutable. Fixes require a new version. The manager
never repairs, overlays, or replaces an installed identity in place. Repeating
an exact install of an existing valid installation is a local no-op. An invalid
installation is an error rather than permission to overwrite it.

## Selection and process dispatch

Selection takes the first applicable source:

1. The first argument `+selector` to `show`/`which`, or to a proxy where
   it is removed before forwarding arguments.
2. A present `QLEISLIUP_TOOLCHAIN` environment variable.
3. The nearest `qleisli-toolchain.toml`, searched from the canonical current
   working directory through its parents to the filesystem root.
4. The exact global default stored in manager settings.

An explicit selector may be an exact version, `stable`, or a registered local
name. A present empty or malformed override is an error. A discovered malformed
declaration is an error. Higher-priority selections do not inspect lower-priority
declarations or settings. Missing installations and failures never trigger
fallback. `sync` accepts and ignores a syntactically valid leading selector;
a leading selector on other manager commands is invalid CLI syntax.

`stable` in inspection or a proxy resolves only through a previously authenticated
local channel observation. It never refreshes metadata or installs a toolchain. An
unknown alias asks for `qleisliup install stable`. A missing repository-selected
release asks for `qleisliup sync`; a missing explicit release asks for
`qleisliup install <version>`. A missing linked directory asks the user to repair
the link. With no selection, ask for an explicit `default` operation.

`which qli` and `which qleisli` print the same selected `bin/qleisli` path.
Process dispatch is implemented on the three supported Unix hosts.

`qli` and `qleisli` map to the selected `bin/qleisli`. Schema 2 releases supply
`qlirgo`, `qlinties`, `qlifmt`, and `qlidoc`. Schema 3 supplies `qlilint` in place of `qlinties`.
Schema 1 releases supply `qargo`, `qlippy`, `qlifmt`, and `qlidoc`. These names map to same-named files.
Development proxy entry points are symlinks to the manager; dispatch recognizes
the invoked name from argv[0], rather than the manager's canonical executable filename.
Stage 4 bootstrap creates these entry points in the managed bin directory.

The manager verifies the selected file exists and is executable, rejects a
recursive dispatch back to itself (including a hardlink to the same device/inode),
and invokes its absolute path with Unix `execve` through nix's safe API. It does
not search PATH or retry ENOEXEC through a shell. The remaining arguments,
including non-UTF-8 arguments, current directory,
and stdin/stdout/stderr are preserved. After exec, exit status and signal behavior
are the tool's own. The selected `bin` is prepended to PATH and
`QLEISLIUP_TOOLCHAIN` is set to the resolved exact version or linked name so
nested tool calls retain the choice. The compiler's `--version`/`--help` are
forwarded rather than interpreted as manager flags.
The resolved absolute home is also passed in `QLEISLIUP_HOME`. Existing PATH
entries, including empty entries and non-UTF-8 bytes, are preserved after the
selected bin; an unset PATH becomes that bin alone. A bin path containing `:`
cannot be represented in Unix PATH and fails before execution. Signal masks and
ignored dispositions follow execve inheritance; the selected tool's runtime
installs its own handlers. No advisory mutation lock is acquired during dispatch.

The proxy supplies a schema 2 or 3 toolchain's absolute native kernel path in
`QLEISLI_KERNEL` when the caller has left that variable unset. An explicit
value is preserved. The proxy records its own injected value in
`QLEISLIUP_DEFAULT_KERNEL`. A nested proxy treats a matching inherited value as
a proxy default and recomputes it for the new selection. An upstream
command-line kernel option keeps its existing precedence.

Inspection and ordinary execution are offline. Expired remote metadata does
not prevent execution of an already installed toolchain. Upstream runtime
options, including external backend overrides, remain upstream interfaces;
authentication of a bundle does not authenticate a separately supplied backend.

## Management CLI

Management success uses exit status 0; operational failures use 1; invalid CLI
syntax uses 2. Stages 1–4 implement every command below. Missing production configuration,
authenticated channel history, or selected installation fails with 1. No management
operation invokes Cargo or builds a toolchain.

| Command | Contract |
| --- | --- |
| `install <version\|stable>` | Authenticate and install one release for the current host. May access the network; does not change the default. |
| `uninstall <version>` | Remove that host's release; preserve its remembered identity and authentication metadata. Reject removal of the configured global default until another default is selected. |
| `[+selector] sync` | Read the nearest repository declaration and install its exact release. Ignore CLI/environment selection overrides; no declaration is an error. An already installed valid release is revalidated under the home mutation lock and needs no network. |
| `default <version\|stable>` | Select an installed exact release now. Reread stable from local authenticated state, validate the installation, and store its exact version under one home mutation lock; no network or implicit install. |
| `list` | List installed releases and registered links in deterministic order, offline. |
| `[+selector] show` | Inspect the active selection, its source, path, components, and authentication history, offline. |
| `[+selector] which [tool]` | Print the absolute selected executable path, offline. Default tool is qleisli; qli is its alias. Missing tools are errors. |
| `pin <version>` | Atomically create or update the declaration in the current directory using an exact version. No install, parent-directory write, or default change. Refuse a malformed existing declaration or a symlink destination. |
| `toolchain link <name> <path>` | Register a canonical local toolchain root without copying or authenticating it. |
| `toolchain unlink <name>` | Remove the registration only; do not delete its directory. |
| `self update` | Authenticate and replace only a bootstrap-owned qleisliup executable. Never change toolchain contents, pins, or the default. Reject external installations, downgrades, and changed remembered identities. Name the proxy links that the managed bin lacks without creating them. |

`show` identifies the selection source as command line, environment, repository
declaration (with its path), or global default. It displays the Qleisli and std
versions, the qrate tool suite version, and its linked Qleisli version separately.
The verifier is displayed as a Qleisli native kernel with its path, embedded
Rust, or a legacy external backend with its protocol and path.
Release authentication is described
as an installation-time fact; a link is `linked / local / unauthenticated`.
Machine-readable inspection schemas are deferred; upstream tools do not depend
on the human-readable output.

`list` excludes the real `.transactions` directory, validates every discovered release and fails on malformed directories,
incomplete inventories, or inconsistent local metadata. It sorts releases by
SemVer identity and host, then links by name. Links are listed as registrations
without claiming their directory contents are valid; show/which validate the
selected linked directory. Explicit default writes ignore selection overrides
and repository declarations, require a complete installed release for this host,
and refuse to overwrite malformed existing settings. Pin does not require the
selected release to be installed.

## Local development links

Registration, unlink, inspection, and Unix execution are implemented.

A local name is a nonempty ASCII identifier beginning with a letter and then
containing letters, digits, `_`, or `-`. `stable`, `beta`, and `nightly` are
reserved. Exact release versions cannot be local names. Re-registering an
existing name fails until it is unlinked. Invalid names fail with CLI status 2.
Input paths may be relative or name a directory symlink; registration resolves
the canonical absolute root and stores it as UTF-8 JSON. Unrepresentable canonical
paths fail. Registration validates without running the compiler, and revalidates
under the home mutation lock before atomically updating links.json. Unlink
requires an existing name, removes only its record, and also works after the
build directory has moved or disappeared. Neither operation changes the default
or a repository pin.

The canonical linked root must contain executable `bin/qleisli`. The qrate tool
suite, its auxiliary tools, and an internal manifest are optional. Missing requested tools
fail without borrowing them from a release or PATH. A link without an internal
manifest has unknown component versions. A supplied manifest must be valid but
cannot confer release authentication. A manifest declaring a directory stdlib
requires std/; an external verifier requires its declared executable. Local
contents may change during development.

Example local workflow (proxy symlinks must already exist):

```sh
qleisliup toolchain link dev /absolute/path/to/build/toolchain
qli +dev check /absolute/path/to/project
```

## Manager state

The default home is `$HOME/.qleisliup`. `QLEISLIUP_HOME`, when present, must be a
nonempty absolute path and replaces that home completely. This enables isolated
tests. An invalid explicit home fails rather than falling back. Read-only
operations do not create a home; pin/default mutations create it and its advisory
lock as needed. The layout below includes managed manager/proxy destinations,
authentication state, downloads, and release receipts. Development
proxy symlinks may live separately, such as in ignored build output.

```text
<home>/
  .mutation-lock
  bin/qleisliup
  bin/{qli,qleisli,qlirgo,qlinties,qlilint,qlifmt,qlidoc,qargo,qlippy} -> qleisliup
  bin/.qleisliup-managed.json    immutable bootstrap ownership marker
  bin/.qleisliup-manager-*/      private update staging, when present
  .qleisliup-manager-*/          private bootstrap staging, when present
  settings.json
  links.json
  channels.json
  identities/
    releases/<version-sha256>/record.json
    managers/<version-sha256>/record.json
  identities.json                legacy identity history, read-only
  metadata/official/
    current.json                atomic pointer to committed TUF state
    generations/state-*/        trusted root, roles, and last observed time
    work-*/                     private mutable tough datastore
  toolchains/.transactions/     private same-filesystem install/removal staging
  toolchains/<version>-<host>/
    bin/
    toolchain.json
    LICENSE
    NOTICE
    .qleisliup-receipt.json
```

Local JSON state formats each carry independent `schema: 1`:

- `settings.json` stores `default`, an exact version or null.
- `links.json` stores `links`, a name-to-canonical-path map.
- `channels.json` stores authenticated observations for `stable` and
  `qleisliup-stable`: version, target name, and target SHA-256. Each version also
  serves as the remembered channel high-water mark. Observations have
  `authenticated: true` and are nested under the top-level `channels` map.
- `identities/` stores one record per product kind and exact version. The key is
  the lowercase SHA-256 of the canonical version string. A closed record has
  `schema`, the exact `version`, and a `hosts` map keyed by supported host.
  Each host entry carries the manifest and artifact targets, their lowercase
  SHA-256 digests, and the positive artifact size. The release targets are
  `releases/<version>/manifest.json` and `releases/<version>/<host>.tar.zst`.
  Manager targets are `qleisliup/<version>/manifest.json` and
  `qleisliup/<version>/<host>/qleisliup`.
- A legacy `identities.json` file remains a bounded, read-only source of
  history. It maps `<version>-<host>` to entries in `releases` and optionally
  `managers`. Combine the matching legacy entries with the addressed record
  and reject disagreements. All hosts for a version share one manifest digest.
  Under the home lock, add a new host by atomically publishing its record with
  all previously known hosts. History survives removal without scanning other
  versions or growing the legacy file. Use a manager that supports the indexed
  ledger for lifecycle writes once the home contains these records.

Missing initial state means unset/empty state. Existing records require their
defined fields (`settings.default` is an exact version or explicit null) and
reject unknown fields, malformed contents, or unsupported schemas. Metadata
reads require regular files, reject symlinks/special files, and are bounded to
1 MiB per file. State is read only when an operation needs it; a higher-priority
selection does not fail because an unused lower-priority setting is malformed.

On Unix, newly created manager-owned home, state, staging, and missing home
ancestor directories request mode 0700; the umask can only remove permissions.
Staging creation explicitly requests this mode rather than relying on allocator
defaults. Published archive directories are normalized to 0755. Existing owned
directories (including state/generation/transaction parents, bootstrap/update
parents, and installed release directories used for selection) must be real, be
owned by the effective user or by root, and have no group/world write bits.
Mode bits alone are not enough: a directory's owner can repopulate it or change
its mode at any time. Reject unsafe ownership or permissions without chown,
chmod, or silently trusting the contents; the ownership diagnostic names the
owner and the current user. A manager run as root therefore rejects a home that
another user owns. Non-writable 0750/0755 directories remain compatible. Home
validation also applies to offline state inspection. This Unix policy assumes
the user's chosen ancestors and filesystem access controls are trusted; it does
not check or change arbitrary existing ancestors, project pin directories, or
unauthenticated linked toolchains.

State updates use an exclusive temporary file in the destination directory,
sync the file, atomically replace the destination, and sync the directory.
New home/directory entries and their parent inodes are also synced before relying
on durable state stored below them. Identity/channel/link writers reject output above
the metadata size limit before replacing the prior record. Identity lookups read
only their addressed version record and the bounded legacy file.
Pin writes the complete supported declaration with mode 0644; settings/links use 0600,
subject to the process umask. Pin replaces comments/formatting rather than
merging unsupported settings. A failure after rename but during directory sync
reports that replacement occurred and durability was not confirmed.
Temporary names are `.qleisliup-state-<16 ASCII alphanumeric characters>.tmp`,
allocated with exclusive creation and collision retries. Before creating one,
reclaim a bounded batch of abandoned state temporaries in that directory while
holding the mutation lock (and the project-directory lock for pins), as specified
below. A killed writer leaves the previous committed record intact until rename.

Mutating commands share a process-scoped advisory lock at `.mutation-lock`;
All mutations serialize through this lock. Pin additionally locks its destination
directory so writers using different homes serialize. The lock covers TUF state,
identity checks, downloads, and install/uninstall. Locks release
on process exit; a leftover filename is not itself a held lock. Inspection does
not create state and never treats staging data as installed.

## Distribution and internal manifests

Release metadata and repository declarations have separate purposes. The
distribution client and archive handling in this section are implemented in Stage 3;
offline inspection validates existing local manifests, receipts, and inventories.
The distribution manifest is a JSON TUF target, not a custom signed envelope.
Versioned targets are fixed under `releases/<version>/`; only channel targets
are mutable. Artifacts use tar.zst and include one `<version>-<host>/` root.
Artifacts refer to TUF target names, not arbitrary download URLs.

Example schema 2 release manifest for Qleisli 0.3.0 and qlirgo 0.2.0:

```json
{
  "schema": 2,
  "qleisli": "0.3.0",
  "std": "0.3.0",
  "std_kind": "embedded",
  "qlirgo": "0.2.0",
  "qlirgo_checker_qleisli": "0.3.0",
  "verifier": {"kind": "qleisli-kernel", "path": "bin/qleisli-kernel"},
  "compiler_commit": "<full upstream commit ID>",
  "verifier_commit": "<full upstream commit ID>",
  "artifacts": {
    "aarch64-apple-darwin": {
      "target": "releases/0.3.0/aarch64-apple-darwin.tar.zst",
      "sha256": "<64 lowercase hexadecimal digits>",
      "size": 12345678
    }
  }
}
```

The schema 2 and 3 checker field records the actual Qleisli frontend linked into the
qlirgo tools. The kernel is an executable using Qleisli's native QIRF interface.
The four bundled qlirgo tools share one product version. Schema 1 uses `qargo`
and `qargo_checker_qleisli` in place of the qlirgo fields. Schema 3 has the
same fields as schema 2 and declares the `qlilint` inventory.

The archive's `toolchain.json` carries the same schema and component identity
fields as the release manifest, plus its exact `host`, excluding `artifacts`.
Validation binds it to the requested version, selected host, release manifest,
and authenticated artifact identity. Every supported schema requires `bin/qleisli`,
`bin/qlifmt`, `bin/qlidoc`, `toolchain.json`, `LICENSE`, and `NOTICE`. Schema 2
also requires `bin/qlirgo`, `bin/qlinties`, and its declared native kernel.
Schema 3 requires `bin/qlilint` in place of `bin/qlinties`.
Schema 1 requires `bin/qargo` and `bin/qlippy` alongside the shared inventory.
Every declared executable must be a regular file with execute permissions.
The installer reads identities from the authenticated manifests.

`std_kind` is `embedded` or `directory`; a directory bundle also requires `std/`.
The same exact Qleisli/std version invariant applies to all three. Schemas 2 and 3 require
`{"kind":"qleisli-kernel","path":"<relative file>"}`. Schema 1 supports embedded
Rust or `{"kind":"external","protocol":<positive integer>,"path":"<relative file>"}`.
Every declared verifier path must resolve to an executable regular file inside
the bundle. Commit fields describe the real upstream
implementations; they are provenance, not correctness evidence. Unsupported
schemas, component arrangements, or missing required fields reject installation.

## TUF authentication and channels

TUF is the sole distribution acceptance authority. Use the Rust `tough` client
for signature thresholds, sequential root rotation, metadata versions/expiry,
delegation, and target length/digest verification. Persist the trusted root and
rollback-detection metadata; keep expiry enforcement enabled. Integration must
validate the locked dependency graph on Rust 1.85 and the supported host matrix.
Stage 3 pins tough 0.24.0 with HTTP support. There is no production embedded root
or endpoint and no user-facing trust/endpoint override. Isolated fixture trust
exists only in the test harness, unreachable from the production executable.

tough's mutable datastore is private to a refresh. Before returning from refresh
(including rejection after authenticated advances), and after each target read,
validate its complete bounded JSON store and copy the replay state to a new
immutable generation, except after an expired deadline as described below:
`root.json`, `timestamp.json`, `snapshot.json`,
`targets.json`, and `latest_known_time.json`. For pinned tough 0.24.0, delegated
role bytes are fetched and verified on every load; their version floors remain
in the persisted signed snapshot. Do not accumulate superseded numbered delegated
cache files across refreshes. Sync files/directories, then atomically switch
`current.json`. The pointer is
`{"schema":1,"generation":"state-<generated name>"}`. Accept the generation name
only when its suffix is exactly six ASCII alphanumeric characters, the same
canonical namespace used by the allocator and cleanup. Restart from that generation's
root, never from an older initial root. Corrupt persisted records fail rather
than allowing tough to ignore malformed optional cached JSON. Once the pointer
is durable, old committed generations can be removed. A killed process may leave
a private work/snapshot directory; it is not an installed release or active trust.

Expiry remains `Safe`. The actual system clock and persisted last-observed time
govern expiry/clock rollback; tests use dates safely in the past/future rather
than disabling enforcement. Metadata limits are 1 MiB per file, 64 MiB per
refresh/persisted store, 2,048 transport requests, 2,048 datastore files, and
1,024 sequential root updates. Signed lengths do not bypass the transport cap.
The transport applies metadata byte caps throughout the eager repository load,
then target-specific bounds apply to target reads. Classification follows that
client phase, so metadata and target endpoints may share a URL prefix. The
request budget includes subsequent target fetches. There are no fixture
clock/environment switches in the production CLI.

Byte and request budgets bound how much a server can send, not how long it
takes. A refresh and each target read therefore also have a wall-clock deadline,
so a stalled or trickling server cannot hold the mutation lock indefinitely. The
whole metadata refresh has 120 seconds. A target read has 60 seconds plus one
second for every 32 KiB of its signed length. When a deadline expires, fail the
operation, discard the private datastore, and do not copy it to a new
generation: tough does not replace datastore files atomically, and a write it
has already started can outlive the cancelled request. The last committed
generation stays current, and the next refresh fetches again whatever the
abandoned one had authenticated. There is no user-facing deadline override.

The repository uses root, targets, snapshot, and timestamp roles. Target namespaces
are `releases/`, `qleisliup/`, and `channels/`, with separate delegated targets
roles. Preserve intermediate numbered roots for old clients. Consistent snapshots
and signed metadata govern target retrieval; the release manifest's artifact
digest and size must also agree with the selected TUF target.

The authenticated `channels/stable.json` target is
`{"schema":1,"qleisli":"0.4.0"}`. The independent
`channels/qleisliup-stable.json` target is
`{"schema":1,"qleisliup":"0.1.0"}`. Channel versions are ordinary release
SemVer without prerelease or build metadata. Record an authenticated channel
observation before using it, even if the subsequent install fails. Refuse a
version below the persisted high-water mark; equal versions are allowed.
Explicit exact installs of older Qleisli releases remain allowed.

TUF metadata rollback checks and semantic channel downgrade checks are distinct.
Authentication alone does not forbid the publisher from signing different bytes
under a previously used release name. The distribution therefore prohibits
republication, and the manager rejects changes to remembered release identities,
including after uninstall. A previously observed manifest digest also binds
the same version across hosts. Stable refresh checks the authenticated manifest
even when its release is already installed; exact reuse is deliberately offline.
A new home has no knowledge of earlier observations.

Sigstore provenance may support public release auditing. It is not a second
client trust root or an additional install acceptance condition.

## Installation transaction and receipts

Installation follows this sequence under the mutation lock:

1. Resolve the requested exact release, authenticating stable if requested.
2. Refresh and authenticate TUF metadata, then fetch the release manifest target.
3. Check version/std invariants, host support, known identities, and target binding.
4. Download the artifact to private temporary storage. Consume the verification
   stream to successful completion and check exact digest/size before unpacking.
5. Extract into a private staging directory on the toolchains filesystem.
6. Validate the internal manifest and complete required inventory; add the receipt.
7. Atomically persist the known identity, then rename the complete staging directory
   to the absent final path. Sync files and containing directories for durability.

Never unpack while the download stream is still awaiting final verification.
Reject absolute paths, `..`, entries outside the single root, duplicate paths,
symlinks, hardlinks, devices, FIFOs, and other special files. Apply bounded
download/extraction limits, reject privileged permission bits, and do not restore
archive ownership. The payload may not supply an installer-owned receipt.
Before accepting the extracted tree, exclusively create and remove the reserved
receipt destination to reject file or directory aliases using the extraction
filesystem's actual naming rules.
No install hooks or archive-provided programs run during validation. Downloads
are limited to 1 MiB for channel/manifest and 512 MiB for artifacts. Extraction
allows at most 2 GiB of decoded tar data, 512 MiB per file, 100,000 tar entries
and filesystem nodes (including implicit directories), a 128 MiB zstd window,
64 path components, and 4,096 UTF-8 path bytes. Paths must be canonical without
empty/dot/parent components or backslashes. Reject distinct directory spellings
that alias an existing directory on the extraction filesystem, including case
folding and Unicode normalization. GNU/PAX extension records are rejected;
packagers must use ordinary file/directory headers. Directory permissions are
normalized to 0755. Reject file modes with privileged bits; normalize regular
files with any execute bit to 0755 and all other regular files to 0644. Required
executables without an archive execute bit still fail inventory validation.
Drain the decoder after tar EOF under the same
budget and reject truncation or nonzero trailing/concatenated payloads.

Failures remove this transaction's staging data where possible, preserve existing
releases/defaults, and return failure. Process termination may leave private
temporary data; later lifecycle mutations reclaim abandoned transactions under
the lock as specified below.
A crash after identity persistence but before rename leaves a remembered identity
with no installation, which is safe to retry. Only complete final directories
with valid receipts count as installed. A final-name collision is validated as
an existing installation or rejected, never overwritten.

The installer-written `.qleisliup-receipt.json` uses the manifest's schema
and tool suite fields alongside `qleisli`, `std`, `std_kind`, `host`,
`verifier`, `manifest_target`, `manifest_sha256`, `artifact_target`,
`artifact_sha256`, `artifact_size`, and `authenticated: true`. It accompanies the
release before publication. Offline inspection requires this record, checks component
agreement with the internal manifest and exact identity agreement with the
remembered ledger, and validates the required inventory. It does not download,
rehash installed bytes, or revalidate TUF signatures. Tests use isolated local
fixtures to exercise record consistency; separate internal tests authenticate
isolated signed repositories and install their test bundles.

Uninstall first validates the installation and rejects the current global default,
then exclusively renames the release into private removal staging, syncs the
toolchains directory, and deletes the staging data. Keep identities, channel/TUF
history, repository pins, and settings. Corrupt installations fail validation;
uninstall does not silently repair or force-remove them. Cleanup/durability failure
after removal reports the actual completed removal and remaining limitation.

Receipt authentication is a statement about the completed install transaction.
It is not proof that local files remain unchanged, that a runtime backend override
is trusted, or that a program is correct. The manager never modifies published
toolchain contents, but cannot enforce immutability against the filesystem owner.

## Stale private data cleanup

Install/sync that require a transaction, uninstall, bootstrap, and self-update
reclaim abandoned private trees after acquiring the home mutation lock and before
creating their own staging. Exact-install reuse takes the home mutation lock and succeeds only after
validation inside that lock. An uninstall that acquires the lock first can
remove the release before reuse. The exact-install reuse path, selection,
default/pin writes, local links, inspection, and proxy execution do not run tree cleanup.
Metadata checkpoints also reclaim unreferenced generations after publishing the
new durable pointer; the current transaction's work directory remains live.

Only the following reserved parent/prefix pairs are eligible, with exactly six
ASCII alphanumeric suffix characters as generated by the staging allocator:

- `toolchains/.transactions/install-*` and `uninstall-*`;
- `metadata/official/work-*` and `metadata/official/generations/state-*`;
- `.qleisliup-manager-*` under home (bootstrap) or `bin` (self-update).

Other names and published toolchains, manager files, receipts, identities,
channel observations, settings, pins, and local links are left alone. Validate
the closed `current.json` schema and generation name before any generation
deletion. A referenced generation must exist as a real directory. Protect its
filesystem identity, including when the pointer uses a case alias. If no pointer
exists, reserved generations are uncommitted and eligible for removal.

Open directory components without following symlinks and delete relative to their
file descriptors. Preflight each candidate tree before deleting its contents;
reject unexpected symlinks, special files, and directory crossings to a different
filesystem. Linux compares `statx` mount IDs when available, which also catches
same-device bind mounts. macOS and Linux without mount IDs compare device IDs.
Interrupted bootstrap trees may contain the canonical `bin` proxy symlinks,
each targeting exactly `qleisliup`; unlink these links without following them.
Any other link target fails cleanup. Scan at most 4,096 entries per parent and
remove at most 32 trees per pass. Each tree allows at most 200,000 descendants and
128 directory levels, checked separately during preflight and deletion. Remaining
trees wait for a later pass. Exceeding a scan limit or encountering invalid state
returns an error; previously reclaimed private trees may already be gone.

Sync directories after removal. A failure after metadata pointer publication
explicitly reports that the checkpoint was published. Cleanup neither repairs
committed state nor discards authentication or rollback history, and does not
authenticate local bytes. Like the rest of the home state, it assumes cooperating
processes obey the lock; it is not a boundary against the filesystem owner.

Atomic state-file cleanup is separate from tree reclamation. Before a state
write, scan at most 4,096 destination-directory entries and remove at most 32
reserved temporary files. Lifecycle cleanup also checks home,
`metadata/official`, and owned `bin` for these files. Accept only
`.qleisliup-state-<16 ASCII alphanumeric characters>.tmp` and the legacy
`.qleisliup-<PID>-<counter>.tmp` namespace (canonical decimal nonzero u32 PID and
u64 counter, with no leading zeroes). Unrelated files and committed records are
untouched. Open/inspect/delete relative to the directory descriptor, reject
matching symlinks or special entries before deleting the batch, and sync after
removal. Remaining files wait for a later write/pass; exceeding the scan bound
fails rather than performing unbounded work. State writes remain serialized,
so live cooperating writers' temporary files are never reclaimed. Inspection,
proxies, and reuse of an installed exact release remain free of cleanup writes.
Writing the receipt in a freshly staged bundle does not scan its payload for
state temporaries: authenticated bundle files may legitimately use those names.

## Bootstrap and self-update

`qleisliup-init` is a native bootstrap executable using the same persistent TUF
client and trust repository as the manager. It detects the supported host and
resolves the independent authenticated manager stable channel. The production
source remains unconfigured; there is no embedded fixture root or endpoint
override. Bootstrap installs the manager and nine relative symlinks to `qleisliup`.
It installs no Qleisli toolchain and modifies no shell startup file. PATH setup
is an explicit printed instruction to the user.

The manager manifest is the immutable TUF target
`qleisliup/<version>/manifest.json`, with closed schema 1:

```json
{
  "schema": 1,
  "qleisliup": "0.1.0",
  "artifacts": {
    "aarch64-apple-darwin": {
      "target": "qleisliup/0.1.0/aarch64-apple-darwin/qleisliup",
      "sha256": "<64 lowercase hexadecimal digits>",
      "size": 12345678
    }
  }
}
```

Only initial supported hosts are accepted. The channel's ordinary exact version,
manifest version, host, immutable target path, SHA-256, and signed target size
must agree. Manager artifacts are raw native executables bounded to 128 MiB;
channel and manifest targets are bounded to 1 MiB. They are independent of
Qleisli, stdlib, and qrate tool suite versions and toolchain archives.

After complete TUF verification, give the staged executable ordinary 0755
permissions, reject text/scripts, and run only its `--version` probe with closed
stdin, a 10-second timeout, and a 1 KiB limit for each captured stream. Require
successful exit, exactly `qleisliup <version>\n` on stdout, and empty stderr.
Run the probe in a separate Unix process group and terminate that group on every
completion path, including success. Keep the leader waitable until signalling
the group, then reap it before validating captured output. On macOS, an EPERM
result for an exited group is accepted only when reaping the leader and a
non-destructive existence check confirm that the group has disappeared. Failure
to terminate a live group rejects the candidate. This cleans up ordinary inherited
helpers; it is not a sandbox against authenticated code that deliberately changes
its process group or session.
The kernel checks actual executability; full CPU/linkage compatibility remains
a production host gate. Rehash after the probe to reject a changed staged file.
This executes authenticated manager code, never unverified download bytes or
archive-provided installation hooks.

For bootstrap, require an absent `<home>/bin`, including refusing an existing
empty directory, symlink, or unrelated command layout. Stage the complete bin
directory on the home filesystem with the manager, nine symlinks, and
`.qleisliup-managed.json` containing `{"schema":3,"host":"<host>","authenticated":true}`.
Sync the contents and persist the manager identity before an exclusive atomic
rename of the directory. Sync the home directory afterward. A rejected transaction
never publishes a partial bin. Existing home state, toolchains, pins, and defaults
are preserved. Both lifecycle operations serialize under the home mutation lock.

Initial bootstrap authenticity requires an out-of-band distribution/verification
method. TUF begins with that trusted executable/root; it does not solve its own
bootstrap authenticity. Test keys and test repositories remain isolated from
production. Production URLs, signing keys, thresholds, expiration schedules,
root ceremony, and publication operations are not configured by local Stages 1–4.

`self update` consults the independent authenticated manager channel and target,
checks host/identity and rejects a downgrade, verifies a staged executable, and
atomically replaces only a bootstrap-owned `<home>/bin/qleisliup`. Require the
running executable's canonical path to be that managed path, the real bin
directory, a valid ownership marker for the current host, and all relative proxy
links required by that marker. Schema 1 ownership requires the original six
links. Schema 2 also requires `qlirgo` and `qlinties`. Schema 3 adds `qlilint`.
Canonicalize both compared
paths so invocation through a
symlink or filesystem case alias of the same executable remains valid. The
managed destination itself must still be a regular file, not a symlink.
Require an executable regular file with one hardlink, no
privileged permission bits, and digest/size matching the remembered identity for
the running Cargo package version. Revalidate under the lock and before publication;
a process still running the old version after another update must rerun the
installed executable. The current process may finish on its old executable
image. Symlinks continue to reference that path. Stage inside bin so replacement
remains on that filesystem,
even if bin and home have different mount points. Persist the verified new
identity before replacing the executable; retain prior identities and the
immutable ownership marker. No mutable version pointer or separate current
receipt must be updated after rename. A same-version update still authenticates
the manifest and checks the remembered identity, then reuses the executable.
Refuse channel rollback below the observed manager high-water mark and candidate
versions below the running version.

Self update never creates, replaces, or removes a proxy link, and never rewrites
the ownership marker. A bin that an older manager bootstrapped therefore still
lacks the proxy names added since: a schema 2 layout has no `qlilint`, and a
schema 1 layout has no `qlirgo`, `qlinties`, or `qlilint`. After a successful
update, including a same-version one, the manager writes a note to stderr after
the success line. The note names the managed bin and each of the nine proxy
names that has no entry there, and gives the command that adds one:
`ln -s qleisliup <name>`, run in that directory. A name with any existing entry
is neither reported nor touched, whatever that entry is. With no absent name
there is no note. A failed update prints none. The note does not change the
exit status, and a failure to write it is ignored because the update is already
published. The manager that performs the update writes the note, so it covers
the names that manager knows. A manager from before this behavior prints
nothing, and the updated manager reports on its next self update.

Before replacement, failures leave the old manager usable. Errors after rename
report completed publication and any unconfirmed durability. A killed process
may leave private staging, reclaimed by a later lifecycle mutation; it is not an
installed manager and does not change the active path. These ownership records describe past authentication and rely
on the local filesystem owner; they are not a boundary against owner tampering.
An externally installed manager, including a package-manager/Cargo installation, refuses
self-replacement and refers the user to that installation method. No toolchain
install command updates the manager implicitly.

## References

- The [threat model](threat-model.md) maps each adversary and attack class to
  its defense and to the tests that hold it in place.
- The [production trust plan](production-trust.md) lists the decisions and
  evidence required before distribution is enabled.
- [The Update Framework specification](https://theupdateframework.github.io/specification/latest/)
  defines metadata roles, root rotation, expiry, and verified target retrieval.
- [tough RepositoryLoader](https://docs.rs/tough/0.24.0/tough/struct.RepositoryLoader.html)
  documents the persistent datastore and expiration enforcement settings.
- [tough Repository](https://docs.rs/tough/0.24.0/tough/struct.Repository.html)
  documents that target streams must finish verification before their bytes are used.
- [Qlirgo toolchain design](https://github.com/MGYamada/qlirgo/blob/v0.2.0/docs/toolchains.md)
  describes the linked frontend and the native acceptance boundary.
