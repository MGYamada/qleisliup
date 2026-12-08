# qleisliup

Qleisli toolchain lifecycle management.

**Qleisli and its tools (qlirgo, qlilint, qlifmt, qlidoc, qleisliup, and qleisliup-init) are independent projects and are not affiliated with, endorsed by, or sponsored by the Rust Project or the Rust Foundation.**

**Rust and Cargo are trademarks of the Rust Foundation.**

The intended end-user installation requires no Cargo or Rust toolchain:
obtain a verified native `qleisliup-init`, install prebuilt Qleisli toolchains,
and select exact versions through qleisliup. Cargo remains a development/build
tool and an optional way to install the manager from source. This end-user
distribution path is **not available yet**; see the
[Cargo-free installation plan](docs/cargo-free-installation.md).

The native distribution goal also excludes a user-installed Lean or Python
environment. Rust and supported Lean kernels are built by the distributor;
Python connections use separately distributed wheels and project-local uv
environments. See the [environment boundary](docs/environment-dependencies.md)
for ownership, exact dependency records, and pending upstream acceptance work.

Local toolchains support Qleisli and qlirgo 0.3.1 with `qlilint` and the native
Qleisli kernel. The Qleisli 0.3.0 and qlirgo 0.2.0 pair remains supported.
See the [local toolchain setup](docs/source-installation.md#use-the-formal-release-pair).

## Current status

The maintainer has decided to temporarily suspend qleisliup development
to focus on developing Qleisli itself. qleisliup is therefore on hold
at version **0.1.7**.

## Security

Report a suspected vulnerability privately, as the
[security policy](SECURITY.md) describes. The
[threat model](docs/threat-model.md) states what qleisliup defends against.
