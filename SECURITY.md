# Security policy

## Supported versions

Security fixes are made on `main` and published as a new version. Only the
latest released version is supported. Earlier versions are not patched, and a
published release is never replaced.

## Reporting a vulnerability

Report privately through GitHub. Open the repository's security page and choose
**Report a vulnerability**, or go directly to the
[private report form](https://github.com/MGYamada/qleisliup/security/advisories/new).
Do not open a public issue or pull request for an undisclosed vulnerability.

A useful report states:

- the qleisliup version (`qleisliup --version`) and the host platform;
- what the attacker controls, for example the network, the contents of a
  repository, a signed archive, or another account on the same machine;
- what the attacker gains;
- the steps or files that reproduce it.

qleisliup is maintained by one person and its development is currently on
hold. No response time is promised.

## Scope

The [threat model](docs/threat-model.md) states which adversaries qleisliup
defends against, and lists its non-goals and accepted risks. A way to defeat a
defense stated there is in scope. So is any way to make the manager or a proxy
run, install, or select something the user did not ask for.

Production distribution endpoints and trust roots are not configured, so
network installation fails closed in released executables. Reports about the
implemented TUF, archive, and installation code are still welcome.

A vulnerability in a dependency belongs with that dependency's maintainers.
Report it here as well when it affects qleisliup as built from its lockfile.
