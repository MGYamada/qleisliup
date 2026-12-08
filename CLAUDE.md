# qleisliup working guidelines

## Keep this file small

Keep `AGENTS.md` and `CLAUDE.md` byte-for-byte identical and within
**100 lines / 6,000 UTF-8 bytes** each. Update both together. Only the user
can explicitly raise these limits. Keep working rules and links here,
specifications in docs, decisions in Issues, and fixture results in Git.
Keep release and publication history in the [changelog](CHANGELOG.md).

## Start from the specification and architecture

Read the [README](README.md), [specification](docs/specification.md), and
[implementation plan](docs/implementation-plan.md) before changing behavior.
User instructions take precedence. Follow the five principles of qleisliup
(Exact, Immutable, Authenticated, Explicit, Independent). Separate selection,
validation, and effects. Bind installed releases to their exact versions,
hosts, and authenticated manifest and artifact identities.

Stages 1–4 cover offline selection and inspection, exact defaults and pins,
local links, Unix proxies, TUF and transactional installation, bootstrap,
and manager self-update. Follow the stages in order. Add later lifecycle work
only on request. Mark planned interfaces separately and never report an
unimplemented operation as successful. Keep README, help, and design docs
consistent about implementation status.

Use English for specifications, public docs, diagnostics, code comments, and
examples. User conversation may follow the user's language. Use lowercase
`qleisliup` and `qlirgo` except at sentence start. Preserve the spelling of
`qleisli-toolchain.toml`.

## Preserve exact selection and independent responsibilities

qleisliup owns toolchain lifecycle and distribution authentication. Qleisli
owns language semantics and acceptance. qlirgo owns qrate operations. Do not
add qrate resolution, a qlirgo or legacy qargo integration library, or
dependencies on sibling checkouts. Follow the
[environment boundaries](docs/environment-dependencies.md). Cargo builds,
packages, and installs the Rust implementation. Never invoke Cargo from
manager operations.

Require exact SemVer repository pins. Preserve selection precedence and
explicit installation boundaries. Keep inspection and proxy dispatch offline.
Keep compiler-only local links visibly local and unauthenticated. Report the
actual stdlib and verifier arrangements. The checker linked into qlirgo or
legacy qargo can differ from the selected compiler.

## Authenticate distributions and preserve installed identities

Use TUF through `tough` with its persistent datastore as the distribution
acceptance authority. Preserve expiry and rollback checks. Do not add bespoke
signing. Production endpoints and initial trust remain unconfigured. Keep
fixture keys isolated from production and fail closed without production trust.
Update the [threat model](docs/threat-model.md) with any change to a defense.

Stage and verify before publication. Never overwrite an installed release.
Preserve remembered identities across uninstall. An install receipt records
past authentication. It establishes neither current integrity nor mathematical
correctness. Keep schema versions independent of product versions.

## Validate changes and keep published artifacts immutable

Keep one Cargo package with Rust edition 2024 and MSRV 1.85. Forbid unsafe
code. Use established parsing and filesystem libraries with fixed versions.
Track `Cargo.lock`, preserve MSRV compatibility across the locked graph, and
ignore build output. Root `Cargo.toml` `[package].version` governs both
executables. Preserve Apache-2.0, LICENSE, NOTICE, and Masahiko G. Yamada's
copyright. Record actual changes in the changelog.

For Rust changes, run the build, tests, `cargo fmt --all --check`, Clippy with
warnings denied, and the [CLI smoke check](scripts/check_cli.sh) on Rust
1.85.0 (MSRV), 1.99.1 (primary), and stable when it differs from the
primary pin. Run relevant stage checks, including the
[Cargo-free installation checks](docs/cargo-free-installation.md) for native
delivery changes. Distinguish completed checks from deferred acceptance cases.

Follow the [publishing guide](docs/publishing.md). Preserve published artifacts
and records. Do not modify sibling repositories or create releases, tags,
signing keys, distribution metadata, or registry publications during local
development. Obtain separate authorization for publication.
