# qleisliup threat model

This document states what qleisliup protects, from whom, and which tests hold
each defense in place. It describes the implementation as it is; the
[specification](specification.md) remains the normative text. Production
distribution is not configured, so the distribution rows describe behavior that
is implemented and tested against fixtures but not yet reachable from a
released executable. The conditions for enabling it are in the
[production trust plan](production-trust.md). Report a suspected vulnerability
privately, as the [security policy](../SECURITY.md) describes.

## What is protected

| Asset | Why it matters |
| --- | --- |
| The tools a proxy executes | A proxy `exec`s a compiler, package tool, or kernel with the user's authority. Choosing or installing the wrong bytes is arbitrary code execution. |
| Installed releases under `toolchains/` | They are immutable under manager operations and bound to an authenticated manifest and artifact identity. |
| Remembered identities and channel high-water marks | They detect republication and channel rollback across uninstall and restart. |
| Persisted TUF state under `metadata/` | It carries the trusted root chain, version floors, and the last observed time. |
| The managed `bin/qleisliup` and its proxies | Self-update replaces the executable that performs every later check. |
| Files outside the manager home | No operation may create, replace, or follow a path outside the home, the staging directory, or the one pin file it was asked to write. |

## Trust boundaries

1. **Distribution to client.** Everything fetched over the network is untrusted
   until TUF accepts it. TUF, through `tough`, is the only acceptance authority.
2. **Authenticated archive to filesystem.** A correctly signed archive is still
   parsed as hostile input: authentication says who published the bytes, not
   that they are safe to extract.
3. **Repository to manager.** `qleisli-toolchain.toml` is read from the current
   directory and every ancestor, on every proxy invocation. A cloned repository
   controls its contents.
4. **Other local users to the manager home.** The home, its state, and its
   releases must be writable only by the user who runs the manager, or by root.
5. **Managed tool to manager.** A candidate manager is executed once, as a
   version probe, before it is published.
6. **Dependencies and CI inputs to the source build.** Crates and actions come
   from third parties. The lockfile and commit SHAs fix which bytes are used.

The user who owns the manager home, the user's environment variables and
command line, root, the kernel, and the filesystem are trusted.

## Adversaries and defenses

### Network attacker or hostile mirror

Controls every byte returned for metadata and targets but holds no signing key.

| Attack | Defense | Implementation | Tests |
| --- | --- | --- | --- |
| Arbitrary software | Signature thresholds on every role; target length and SHA-256 checked while streaming; nothing is extracted or executed before the full digest matches | `distribution::Client::load`, `download_inner` | `expiry_signature_delegation_and_metadata_mix_match_fail_closed`, `target_final_digest_and_length_are_verified_before_extracting`, `a_transport_error_after_all_target_bytes_prevents_extraction_and_publication`, `quorum_roles_reject_metadata_signed_below_their_threshold` |
| Rollback | Persisted root chain and version floors; restart resumes from the committed generation, never the initial root; a rejected refresh persists nothing unauthenticated | `checkpoint`, `copy_store`, `validate_cached` | `rollback_and_corrupt_cached_state_are_rejected_after_restart`, `snapshot_rollback_with_a_new_timestamp_and_backward_clock_are_rejected`, `a_rejected_snapshot_is_not_persisted_and_does_not_poison_later_refreshes` |
| Indefinite freeze | Expiry enforcement stays `Safe`; the last observed time is persisted so a clock set backwards does not revive expired metadata | `tough::ExpirationEnforcement::Safe`, `latest_known_time.json` | `expiry_signature_delegation_and_metadata_mix_match_fail_closed`, `snapshot_rollback_with_a_new_timestamp_and_backward_clock_are_rejected`, `manager_channel_downgrade_and_expired_tuf_metadata_preserve_the_manager` |
| Mix-and-match | Consistent snapshots; the manifest's artifact digest and size must equal the selected TUF target | `install::transaction`, `manager::transaction` | `authenticated_manifest_mismatch_missing_inventory_and_binding_are_rejected`, `mutated_release_manifests_never_bind_another_version_host_or_artifact` |
| Endless data | 1 MiB per metadata file, 64 MiB and 2,048 requests per refresh, 2,048 datastore files, 1,024 root updates; target streams stop at the signed length; signed lengths above the per-kind bound are refused before download | `distribution::Bounded`, `Client::info`, `copy_store` | `one_metadata_response_is_bounded_whatever_its_chunking`, `a_refresh_is_bounded_in_total_metadata_bytes_across_clones`, `a_refresh_is_bounded_in_requests_including_target_reads`, `a_persisted_store_is_bounded_in_file_count`, `root_update_chains_are_followed_and_capped`, `a_target_stream_beyond_its_signed_length_is_abandoned_at_once`, `signed_target_lengths_outside_their_bounds_are_rejected_before_download`, `signed_metadata_lengths_do_not_override_the_absolute_transport_limit` |
| Slow retrieval | A refresh and each target read have a wall-clock deadline; an expired deadline publishes no metadata generation and releases the mutation lock | `distribution::Deadlines` | `a_stalled_refresh_ends_at_its_deadline_and_publishes_no_metadata`, `a_stalled_target_ends_at_its_deadline_and_the_installation_can_be_retried`, `deadlines_match_the_specification_and_scale_with_the_signed_length` |
| Wrong role signs a target | Delegated roles are confined to `releases/`, `qleisliup/`, and `channels/` | `tough` delegation paths | `delegated_roles_cannot_sign_targets_outside_their_namespace` |

### Compromised signing key

Holds the timestamp, snapshot, or a delegated targets key, but not a root
quorum.

- Root rotation is sequential and threshold-checked, so recovery is a root
  update that old clients can follow:
  `sequential_root_rotation_is_persistent_including_on_failed_refresh`,
  `root_threshold_and_skipped_version_are_enforced`.
- A signed release cannot be replaced under its name. The first observed
  manifest and artifact identity is remembered, including after uninstall, and
  a manifest digest binds the same version across hosts:
  `remembered_identity_rejects_republication_after_uninstall`,
  `stable_refresh_rejects_republication_even_while_release_is_installed`,
  `remembered_manager_identity_rejects_republication_after_interrupted_publication`.
- A channel cannot move below its persisted high-water mark:
  `stable_high_water_default_freeze_and_explicit_older_install`,
  `malformed_signed_channels_are_rejected_without_recording_an_observation`.

A compromised `releases/` or `qleisliup/` key can still sign a **new** malicious
version, and a compromised `channels/` key can move a channel forward to any
signed version. Limiting that is a matter of key custody and thresholds, which
the production trust plan covers. There is no revocation channel for an already
installed release.

### Authenticated but hostile archive

Assumes the publisher's key signed an archive built to attack the client.

| Attack | Defense | Tests |
| --- | --- | --- |
| Links, devices, FIFOs, PAX or GNU extension records | Only regular files and directories are accepted | `every_archive_entry_type_except_files_and_directories_is_rejected`, `dangerous_archives_and_extraction_limits_are_rejected` |
| Path traversal, absolute or noncanonical names, aliases | UTF-8 canonical relative names under one root name, at most 64 components; exclusive creation rejects duplicates and filesystem aliases | `unconfined_and_noncanonical_archive_names_are_rejected`, `archive_depth_is_bounded_at_sixty_four_components`, `archive_paths_cannot_change_type_or_repeat`, `archive_directory_aliases_are_rejected_when_the_filesystem_normalizes_names`, `archives_cannot_supply_filesystem_aliases_of_the_installer_receipt` |
| Set-user-ID, set-group-ID, sticky, or writable modes | Privileged bits are rejected; published modes are normalized to 0644, 0755 | `privileged_and_malformed_archive_modes_are_rejected`, `signed_archive_modes_are_normalized_before_publication` |
| Decompression bombs | 2 GiB expanded, 512 MiB per file, 100,000 entries, 128 MiB zstd window; trailing data is drained and rejected | `default_limits_match_the_specified_bounds`, `inconsistent_archive_sizes_are_rejected`, `zstd_frames_above_the_window_limit_are_rejected`, `individual_archive_limits_truncation_and_hidden_frames_fail` |
| Anything the tables above miss | Fixed-seed mutation of tar headers and compressed bytes: no panic, nothing outside the staging tree, no links or special files, only normalized modes | `mutated_archives_never_escape_or_publish_unsafe_nodes` |

Extraction happens in private staging; a release is published by one rename
and is never overwritten:
`failure_boundaries_preserve_old_install_and_default_with_safe_retry`,
`concurrent_installs_serialize_and_never_replace_an_existing_release`.

### Hostile repository content

Controls the files of a directory the user enters, including
`qleisli-toolchain.toml` in it or in any ancestor the attacker can write.

- A declaration is a closed schema holding one exact SemVer version. It cannot
  name a channel, a range, a path, a release directory, or a linked toolchain:
  `repository_versions_are_exact_and_the_schema_is_closed`,
  `an_ancestor_declaration_selects_only_an_installed_exact_release_and_is_named`,
  `an_ancestor_declaration_makes_a_proxy_run_only_an_installed_exact_release`.
- Parsing is bounded to 1 MiB and survives deep nesting and mutation:
  `hostile_declarations_fail_without_exhausting_the_process`,
  `mutated_declarations_yield_an_error_or_one_canonical_exact_version`.
- A declaration that is a symlink, FIFO, or directory is an error, never
  followed and never blocking:
  `a_symlinked_declaration_on_the_search_path_is_an_error_not_a_selection`,
  `fifo_declarations_and_state_files_fail_promptly_and_are_preserved`.
- Selection and proxy dispatch are offline. A missing release is reported with
  the declaration that asked for it; nothing is fetched:
  `proxies_apply_all_four_selection_sources_without_authentication_refresh`.
- `qleisliup pin` writes only the current directory's declaration and refuses a
  symlink destination:
  `symlink_pin_and_settings_destinations_are_never_followed_or_replaced`.

### Another local user

Can create files in shared directories and race the manager, but cannot write
the user's home directory.

- Managed directories must be real, owned by the effective user or root, and
  not group- or world-writable. Unsafe directories are rejected, not repaired:
  `existing_managed_directories_reject_shared_write_permissions_without_chmod`,
  `inspection_rejects_unsafe_home_and_installed_release_directories`,
  `a_symlinked_home_or_release_tree_is_never_trusted`,
  `managed_directories_must_be_owned_by_the_effective_user_or_root`.
  CI also runs the owner rule against real foreign and root ownership, where
  sudo is available: `scripts/check_ownership.sh`.
- State is read without following links and without blocking, bounded to 1 MiB:
  `bounded_reads_reject_links_and_special_files_without_blocking`,
  `bounded_metadata_rejects_oversized_files`.
- State is replaced atomically through an exclusive temporary file, never
  through a symlink or special file:
  `state_replacement_refuses_special_destinations_and_leaves_no_temporary`,
  `state_temporary_cleanup_rejects_links_and_special_entries`.
- The mutation lock is a regular file opened without following links:
  `the_mutation_lock_is_never_followed_and_must_be_a_regular_file`,
  `a_linked_or_special_mutation_lock_stops_every_state_change`.
- Stale staging is deleted relative to opened directories, without crossing
  links or mounts:
  `lifecycle_cleanup_rejects_symlinks_special_files_and_invalid_pointers`,
  `equal_device_does_not_override_distinct_mount_ids`.
- A tool must be a regular executable file that is not the manager itself:
  `special_file_tools_are_rejected_before_execution`,
  `recursive_hardlinks_and_tool_symlinks_are_rejected`.

### Hostile manager candidate

A signed `qleisliup` binary that misbehaves when probed.

- The probe runs with a timeout and an output limit, in its own process group,
  and its descendants are terminated:
  `rejected_version_probes_terminate_their_helpers`.
- The candidate is hashed again after the probe, so it cannot replace itself:
  `candidates_that_change_during_the_probe_or_write_diagnostics_are_rejected`.
- A failed update leaves the old manager and its proxies in place:
  `every_prepublication_failure_preserves_the_old_manager_and_allows_retry`,
  `hostile_signed_manager_manifests_and_channels_never_replace_the_manager`.

The probe does execute the candidate. It is authenticated first, and running
it is not a sandbox.

### Compromised dependency or build input

Publishes a crate version or changes an action that the source build consumes,
but cannot write this repository.

| Attack | Defense | Enforced by |
| --- | --- | --- |
| A different crate version enters a build unreviewed | Direct dependencies are pinned with `=`; `Cargo.lock` is tracked and packaged; CI builds with `--locked` or `--frozen` and fails when the lockfile changes | `Cargo.toml`; the `rust` jobs of `.github/workflows/ci.yml` |
| A locked version is later found vulnerable, or is yanked | An audit checks every locked package against the RustSec advisory database and the crates.io index, weekly and on each change to the dependency files; Dependabot alerts and security updates are enabled | `deny.toml`; `.github/workflows/audit.yml`; repository settings |
| A dependency comes from another registry or a Git source, or carries an unreviewed license | crates.io is the only allowed source, and every license expression must be satisfiable from an allow-list | `deny.toml` |
| An action reference is repointed to other code | Actions are referenced by full commit SHA, which the repository requires; workflow tokens are read-only and are not left in the checkout; Dependabot is configured to propose action updates for review | repository setting; `.github/workflows/`; `.github/dependabot.yml` |
| A published source release is altered | Immutable releases fix the tag and assets at publication, and a ruleset refuses to update or delete a `v*` tag | repository settings; the [publishing guide](publishing.md#github-release) |

The audit reports known problems only. It is not a required check, so a new
advisory does not block unrelated work, and GitHub disables its schedule after
60 days without repository activity. The repository also has secret scanning
with push protection and CodeQL default setup for Rust and workflow files.

## Non-goals

- **Tampering by the home's owner or root.** The owner can edit any state file,
  receipt, or installed tool. A receipt records that authentication happened at
  installation; it does not establish current integrity. Damaged state fails
  closed where it can be detected
  (`mutated_state_files_fail_closed_or_remain_valid_records`,
  `semantic_changes_to_installed_records_are_detected`), but that is robustness,
  not a security boundary.
- **Sandboxing tools.** A selected tool runs with the user's full authority.
- **Linked toolchains.** `qleisliup toolchain link` registers a local,
  unauthenticated build. It is reported as such and is never selected by a
  repository declaration.
- **Language-level correctness.** qleisliup authenticates distributions. It
  makes no claim about what a compiler or kernel accepts.
- **Availability against a network attacker.** A mirror can always refuse to
  serve. The bounds above keep refusal from consuming unbounded time, memory,
  or disk.

## Accepted risks

- **Ancestor declarations.** A writable ancestor directory can pin any
  directory below it to an older release the user has installed. The release is
  still authenticated, and `qleisliup show` names the declaration. Users who
  work under shared directories should check `show` or set
  `QLEISLIUP_TOOLCHAIN`.
- **Environment.** `QLEISLIUP_HOME`, `QLEISLIUP_TOOLCHAIN`, `HOME`, and `PATH`
  are trusted. Whoever controls the environment controls selection.
- **Ancestors of the home.** Only the home and the directories below it are
  checked. A user who places the home under a directory someone else controls
  has given up the boundary.
- **Installed toolchain commits.** The receipt does not bind the
  `compiler_commit` and `verifier_commit` fields of an installed
  `toolchain.json`; they are informational.
- **No revocation.** A release that was validly signed and installed stays
  selectable after its key is rotated out. Removing it is
  `qleisliup uninstall <version>`.
- **First download of `qleisliup-init`.** TUF protects everything the
  bootstrap executable fetches, not the executable itself. See the production
  trust plan.
- **Unflagged dependency versions.** A malicious or defective crate version
  that no advisory names is not detected. A change of pin is reviewed by hand.
- **Build environment.** The Rust toolchain that rustup installs, the CI
  runner images, system packages, and the audit action's container are
  trusted. Builds are not checked for reproducibility.
- **Release tag signatures.** Tags up to 0.1.7 are unsigned, and their origin
  rests on GitHub access control and the tag ruleset. The 0.1.8 tag is signed
  with the maintainer's SSH key, and GitHub reports it verified. Signing is a
  step of the publishing guide that no setting enforces. A signature names the
  key that made the tag. It does not show that the tagged source was reviewed,
  and that key is a single key on the maintainer's machine.

## Keeping this document true

Every test named above exists in the tree. When a defense changes, change its
row and its test in the same commit. A defense without a test belongs under
accepted risks until it has one.
