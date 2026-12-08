# Production trust plan

Production distribution is not configured. `Source::official()` fails closed,
no root is embedded, and no endpoint exists. This document lists what must be
decided and demonstrated before that changes. It proposes values so they can be
reviewed; **it approves none of them, assigns no custodian, and creates no key,
metadata, endpoint, or release.** The [threat model](threat-model.md) explains
what the choices defend against, and the
[Cargo-free installation plan](cargo-free-installation.md) describes the
artifacts and layout they apply to.

## Activation gate

Activation is one reviewed change that embeds the first public root and the
fixed endpoints. It may be made only after every row below has a recorded
decision and its evidence.

| # | Decision | Evidence required |
| --- | --- | --- |
| 1 | Role layout, thresholds, and expiry intervals | Signed-off table in the decision record |
| 2 | Named custodians and key storage for every offline key | Custody record, without key material |
| 3 | Root ceremony procedure | Written script; a rehearsal on throwaway keys |
| 4 | Rotation and compromise recovery procedures | Each rehearsed against a staging repository with retained metadata |
| 5 | Immutable target storage and publication order | Storage configuration and a rejected overwrite attempt |
| 6 | Metadata and target endpoints | Fixed HTTPS origins under the project's control |
| 7 | Refresh service for timestamp and snapshot | Runbook, expiry monitoring, and an alert that fired in rehearsal |
| 8 | Client transport configuration | The checklist below, each item with a test |
| 9 | First-executable verification method for `qleisliup-init` | Published instructions that verify before execution |
| 10 | Staging acceptance | The scenarios in the Cargo-free plan, run against real hosting |
| 11 | Independent review of the client and the ceremony | Reviewer, scope, findings, and their resolution |

### Proposed role layout

These are starting points for review, following common TUF practice. The test
fixtures use one key for targets, snapshot, and timestamp; production must not.

| Role | Proposed keys and threshold | Proposed custody | Proposed expiry |
| --- | --- | --- | --- |
| root | 3 keys, threshold 2 | Offline hardware tokens in separate locations | 365 days |
| targets | 2 keys, threshold 1; signs delegations only | Offline hardware tokens | 365 days |
| `releases/` delegation | 2 keys, threshold 1 | Offline; used per toolchain release | 90 days |
| `qleisliup/` delegation | 2 keys, threshold 1; distinct from `releases/` | Offline; used per manager release | 90 days |
| `channels/` delegation | 2 keys, threshold 1 | Offline; used per promotion | 90 days |
| snapshot | 1 key | Online refresh service | 7 days |
| timestamp | 1 key | Online refresh service | 1 day |

Points to settle with the table:

- Whether a single maintainer can meet a root threshold of two without the
  keys sharing a failure. If not, name a second custodian before activation.
- Key type. `tough` verifies Ed25519, ECDSA P-256, and RSA. Choose what the
  selected hardware signs natively; do not export private keys to sign.
- Whether the online roles may share a host. A compromise of both permits a
  freeze or a mix of already signed targets until expiry, not new software.
- `consistent_snapshot` should be true so that published objects are never
  rewritten in place.
- A root shorter than its expiry interval strands clients only if numbered
  roots are lost. Retain every `<n>.root.json`; the client follows at most
  1,024 sequential updates.

### Rotation and recovery

Write each as a runbook and rehearse it on staging before activation.

| Event | Response | Residual exposure |
| --- | --- | --- |
| Scheduled rotation of any key | New root (or new delegation) signed by the old and new thresholds; publish; confirm an old client follows the chain | None |
| Timestamp or snapshot key compromise | Root replaces the key; bump versions | Freeze or mix-and-match of signed targets until the replacement is fetched |
| Delegated key compromise | Targets role replaces the delegation key; audit every target that key signed | A malicious **new** version may have been installed; remembered identities prevent replacing a version a client already observed |
| One root key compromise | Remaining quorum rotates the root | None if below threshold |
| Root threshold compromise | No in-band recovery. Publish an advisory and a new bootstrap executable with a new root | Complete, for clients that refresh from the attacker |

There is no revocation channel for a release that was validly signed and
installed. Decide before activation whether one is needed (see open items).

### Target storage and publication order

- Targets are write-once. Use storage that refuses overwrite and delete of an
  existing object, with credentials for target upload separate from those for
  metadata publication.
- Publish in order: target objects, delegated role metadata, targets, snapshot,
  timestamp. A client must never see metadata that references an absent object.
- Stage and validate every declared host for a version before promoting a
  channel. Toolchain and manager promotion stay independent.
- Source releases and CI inputs are immutable as well. Immutable releases and
  required full commit-SHA pinning for Actions were enabled in the repository
  settings on 2026-12-08. Keep both enabled, and follow the release order in
  the [publishing guide](publishing.md#github-release).

## Client activation checklist

Each item is a code change with a test, made in the activation change or
before it. None is implemented today, because there is no production source.

1. **Configure the transport explicitly.** Do not use `tough::DefaultTransport`:
   it also accepts `file:` and `http:` URLs. Build an HTTP-only transport.
2. **Size the timeouts for the largest target.** `tough` 0.24.0 defaults to a
   30-second total timeout per request, a 10-second connect timeout, and four
   tries. A 512 MiB archive cannot finish in 30 seconds on most links. Set the
   per-request timeout with `HttpTransportBuilder::timeout`, and let the
   refresh and target deadlines in `distribution::Deadlines` bound the whole
   operation.
3. **Require HTTPS.** Reject any metadata or target URL whose scheme is not
   `https` before a request is made, and test that an `http:` or `file:` source
   cannot be constructed.
4. **Decide the redirect policy.** `tough` 0.24.0 builds its `reqwest` client
   with only the two timeouts, so redirects are followed, including to another
   origin. TUF still authenticates the bytes, but a redirect can move the
   request to a host or scheme the project does not control.
   `HttpTransportBuilder` has no redirect setting. Either accept this and
   record why, or implement `tough::Transport` directly over a client with
   redirects disabled and HTTPS enforced.
5. **Decide proxy handling.** The default client honors the proxy environment
   variables. That is usually wanted behind corporate proxies and does not
   weaken TUF. Record the decision and keep proxy credentials out of
   diagnostics.
6. **Embed the root.** Include the approved `root.json` with `include_bytes!`
   in a reviewed build, within the 1 MiB limit. Do not read a root or an
   endpoint from the environment, a file, or the command line.
7. **Keep TLS as defense in depth.** Certificate validation is done by the TLS
   stack that `tough` selects, which in the locked graph is rustls with the
   platform verifier. It protects privacy and reduces exposure; it is not the
   acceptance authority and must not become one.
8. **Calibrate the deadlines.** The defaults are 120 seconds for a refresh and
   60 seconds plus one second per 32 KiB for a target. Confirm them against the
   real endpoints and the slowest supported link, and that an expired deadline
   releases the mutation lock and leaves the previous state usable.
9. **Send no user data.** Requests carry no account, hostname, path, or
   project detail, in headers or URLs.
10. **Fail closed on partial configuration.** A build with a root but no
    endpoints, or the reverse, must still report that production distribution
    is not configured.

## First download of `qleisliup-init`

TUF authenticates everything the bootstrap executable fetches. It cannot
authenticate the executable that contains the root. That first download needs a
verification identity established independently of the downloaded bytes. The
options are not exclusive:

| Option | Verifies before execution | Depends on | Notes |
| --- | --- | --- | --- |
| Build from source with `cargo install qleisliup --locked` | Yes, by building | crates.io and the Rust toolchain | Available today; needs no new trust, but is not Cargo-free |
| Platform code signing (Apple Developer ID with notarization) | Yes, enforced by the OS on first launch | Apple's signing infrastructure | macOS only; needs an enrolled identity |
| Build provenance attestation checked by the user | Yes, if the user runs the check | The CI provider's attestation service and its transparency log | Works on every host; an audit aid, not a client trust root |
| Detached signature from a long-lived offline release key | Yes, if the user has the key from an independent source | A key published in several independent places | Adds a key to protect and rotate |
| Distribution package managers | Yes, by the packager's checksum | Each packager | Out of the project's control; useful once others adopt it |

Excluded by the Cargo-free plan and by this one: an unsigned download script,
and a checksum hosted beside the binary it describes.

Whatever is chosen is out-of-band verification of one executable. It is not a
second acceptance authority: after bootstrap, only TUF decides what is
installed, including manager updates. Do not advertise a runnable download
command until the chosen method exists and is documented.

## Open items

- **Revocation.** Whether to add an authenticated list of withdrawn versions
  that the client refuses to select or warns about, and how that interacts with
  offline selection.
- **Staging repository.** Where it lives, who operates it, and which
  acceptance scenarios must pass on it for every client release.
- **Independent review.** Scope and timing of an external audit of the client,
  the ceremony, and the publication pipeline.
- **Expiry operations.** Who is paged when the timestamp is close to expiry,
  and what users see when a refresh service outage freezes installs.
- **Transparency.** Whether published metadata versions are also recorded in a
  public append-only log for third-party monitoring.

## Decision record template

Copy one block per gate row into the pull request that proposes activation.

```text
Decision:      <gate row number and title>
Value:         <what was chosen>
Alternatives:  <what was considered and why it was not chosen>
Approved by:   <name>
Date:          <YYYY-MM-DD>
Evidence:      <link to the rehearsal log, test, or configuration>
Review:        <reviewer and outcome>
```
