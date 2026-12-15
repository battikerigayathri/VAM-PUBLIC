---
feature: Guest kernel upgrade
code: GK
lane: guest-kernel (branch fix/guest-kernel)
phase: GK1
status: shipped (2026-12-15, release guest-kernel GK1-GK2, v0.1.0-rc.8)
approved_by: Roshan (owner), 2026-12-14 07:32Z, all recommended answers (GK-R8 and GK-R9 in; handler proof by VM test; release PR labelled `release`)
design: design/guest-kernel.md (§1 what it solves, §2 flow, §3 Data, §4 Interfaces, §5 safety, §6 failure paths, §7 changes, §8 GK1, §9 answers 1, 2, 4, 5, §10 decisions)
tracker: project files guest-kernel/design.md
new_routes: []
locked_decisions_relied_on:
  - scripts/assets.pins is the one source of the Firecracker and guest kernel pins: scripts/e2e/firecracker-assets.sh sources it, `vam node init` embeds it (node_init.rs:23-24), and the lane's asset cache key hashes it (rust.yml `assets-cache`)
  - The golden snapshot key hashes the guest kernel (golden.rs:250, 314-317); a parked run whose golden key differs resumes the old way (refusal `GoldenKeyChanged`, suspend.rs:1068-1070; "suspend fell back" note, manager.rs:157, 283)
  - A release PR needs a green microVM lane (rust.yml `release lane (microVM)`, launch audit S4)
  - Node assets are x86_64 only (`check_platform`, node_init.rs:241); FC_VERSION stays v1.16.1
  - Process mode is a test build and isolates nothing (architecture/isolation.md)
---

# GK1: Move the kernel pin to 6.18

## Intent

The pinned guest kernel moves from `vmlinux-6.1.155` (built without Landlock) to Firecracker's
`vmlinux-6.18.65`, whose published config has Landlock on (first in `CONFIG_LSM`), seccomp filters,
vsock, virtio block and net, ext4, FUSE and overlay. With no code change in `vam-runtime`, the guest
then probes Landlock ABI 7, so `exec.rs` applies its folder rules to every `run` and skill tool
command, and page-app handlers get their no-network rule instead of being refused. GK1 changes the
pin, proves the microVM lane still passes, proves both Landlock paths on a real 6.18 guest, and
measures boot and restore time against 6.1.

## Out of scope

- GK2: `run` and skill tools refusing without Landlock in VM mode, the tool-confinement scenario,
  docs wording on the refusal, and moving tool confinement to "proved" (design §8 phase 2).
- The page_publish listing issue on the microVM lane that keeps the three page-app handler
  scenarios pending (see Note for the owner 1).
- ARM nodes, Landlock ABI 6 scoping, Landlock audit logs, the guest's Landlock level in node
  status (design §8 "later"). Firecracker version change. Process mode.
- The release PR and node rollout (one release after GK2, design §9 answer 5).

## Allowed routes

None. No route, event, field, tool, CLI flag or receipt change. Receipts already carry
`kernelDigest` and show the new kernel unchanged (design §3).

## Requirements

**GK-R1.** WHEN the lane fetches assets or `vam node init` installs a node, THE SYSTEM SHALL use the pins `KERNEL_NAME="vmlinux-6.18.65"`, `KERNEL_URL="https://s3.amazonaws.com/spec.ccfc.min/firecracker-ci/20261209-90f750c9a2cf-0/x86_64/${KERNEL_NAME}"` and `KERNEL_SHA256="1fd20d8cca2c2e332e42eb5594e5765f2d05bb960ad55235667d74b990b33942"` from `scripts/assets.pins`, and SHALL refuse a downloaded kernel whose sha256 differs, writing nothing.
Unproven: existing checks; `scripts/e2e/firecracker-assets.sh` (`sha_ok`, line 65; a mismatch exits non-zero and removes the `.part` file) on the lane, hermetic test `a_wrong_sha256_writes_nothing` (node_install.rs), and `the_pins_are_the_ones_firecracker_assets_sh_sources` (node_init.rs; extended to assert `KERNEL_NAME` is `vmlinux-6.18.65` and the URL uses the dated prefix, not `v1.15`)
Status: met

**GK-R2.** WHEN the microVM lane runs, THE SYSTEM SHALL boot every guest on the 6.18.65 kernel, and no VM test or `needs: firecracker` scenario SHALL do worse than on main (a passing one stays passing; a pending one still fails at its `expectFail` step or now passes).
Scenario: every non-retired `needs: firecracker` scenario on the lane, plus the lane's VM tests (vam-core, vamd, jailer); the wave PR lists the lane's scenario summary beside a main baseline run's
Status: met

**GK-R3.** WHEN a `run` or skill tool command starts in a guest on the pinned kernel, THE SYSTEM SHALL probe Landlock ABI 4 or later (7 on 6.18.65) and apply the folder rules in `exec.rs` instead of the "kernel unsupported" fallback, so a write outside the read-write set (`/work`, the workspace, `/tmp`, `/dev`) is denied while a write in `/tmp` works.
Unproven: no scenario can read the guest's Landlock ABI; VM test `guest_on_the_pinned_kernel_applies_tool_folder_rules` (new, in the vam-core VM tests (e.g. `crates/vam-core/tests/integration.rs`), `#[ignore = "needs KVM: firecracker lane"]`, run by an existing lane VM test step). Through `ExecuteTool` (`sh`) it reads the guest's Landlock ABI with the `landlock_create_ruleset` version query (e.g. the standard base's Python), asserts it is 4 or more and prints `GUEST_LANDLOCK_ABI: <n>` (added to the summary's measure table); then checks a world-writable folder outside the read-write set (e.g. `/var/tmp`, mode asserted first) refuses a write and `/tmp` takes one
Status: met

**GK-R4.** WHEN GK1 is ready to merge, THE SYSTEM SHALL have boot and restore time on the lane measured against the 6.1 baseline from main and recorded in the wave PR: `COLD_BOOT_TO_REGISTERED_LATENCY`, `DAEMON_E2E_REAL_BOOT_TO_RUNNING_LATENCY`, `HONEST_COLD_BOOT_LATENCY`, the median of the `restore timing:` steps per golden restore, and `golden bake timing:`, each as the median over at least three lane runs per side. WHEN boot to registered or golden restore is more than 20% slower, THE SYSTEM SHALL NOT merge, and the numbers go back to the owner.
Unproven: a measurement, not a test; baseline from `workflow_dispatch` of rust.yml on main with `lane_only`, read from the lane's job summary; checked by the spec review
Status: met

**GK-R5.** WHEN a node that baked a golden snapshot on 6.1 starts on 6.18.65, THE SYSTEM SHALL NOT restore from that snapshot (its key hashes the kernel) and SHALL bake a new one; a run parked on 6.1 SHALL resume the old way with the existing "suspend fell back" note.
Unproven: existing behaviour; kept by `a_same_size_file_rewritten_in_place_gives_a_new_key` and `a_same_size_file_renamed_over_gives_a_new_key` (golden.rs), hermetic tests `resume_falls_back_on_each_reason` and `between_runs_falls_back_on_each_reason` (golden key differs); on the lane the summary's `golden key:` line shows `cached=false` on the first bake after the pin change
Status: met

**GK-R6.** WHEN a page-app handler runs in a guest on the pinned kernel, THE SYSTEM SHALL run it (not refuse it as `machine_unavailable`) with its no-network rule applied, so its TCP connect to an outside address is refused.
Unproven: the scenarios that would show it are pending on a separate publish issue; VM test `guest_on_the_pinned_kernel_runs_handlers_without_network` (new, same file, `#[ignore = "needs KVM: firecracker lane"]`, same lane step as GK-R3): `RunAppHandler` with a handler in the workspace returns a response, not error code 14, writes its snapshot, and reports its TCP connect refused. The `app_handler.rs` confinement tests stay unchanged (they run on the host kernel). `an-app-handler-cannot-reach-the-network-or-secrets`, `an-app-call-in-a-live-run-cannot-dial-the-guest-proxy` and `app-data-survives-a-guest-crash-from-its-last-checkpoint` stay `pending` with their comment unchanged unless they now pass
Status: met

**GK-R7.** WHEN GK1 merges into the lane, THE SYSTEM SHALL have no file outside history name `vmlinux-6.1.155` as the pin: `design/release-artifacts.md:54` names `vmlinux-6.18.65`. Wording on the Landlock fallback (`runtime/tools.md:274-275`, `architecture/isolation.md:86-89`) and the `unproven` line of `tool-process-confinement-setuid-1000-env-scrub` (`e2e/docs-features.yaml`) stay as they are for GK2.
Unproven: docs; checked by the spec review (`grep -rn 6.1.155` outside `.cursor/workstreams/` finds only design/guest-kernel.md; `scripts/assets.pins` and `design/release-artifacts.md` change under GK-R1 and this requirement)
Status: met

**GK-R8.** WHEN `vam node init` runs on a node whose kernel and recorded pin are a sha256 that is not the embedded `KERNEL_SHA256`, THE SYSTEM SHALL report the `kernel` check as wrong (naming both sha256 values and the fix `vam node init`) and the install SHALL fetch the pinned kernel; a recorded pin that is not a sha256 (test fixtures) stays "not compared".
Unproven: approved by the owner 2026-12-14 (Note for the owner 2); hermetic tests `a_kernel_from_an_older_pin_is_wrong` (new, node_init.rs) and existing `node-init-run-twice-changes-nothing-and-shows-the-key-once`, `node-init-check-names-what-is-missing` still pass
Status: met

**GK-R9.** WHEN a PR changes `scripts/assets.pins`, THE SYSTEM SHALL run the microVM lane for it (the path is in `vm_paths` of `scripts/ci/plan.sh`), with no `CI: lane=yes` needed.
Unproven: CI plumbing; approved by the owner 2026-12-14 (Note for the owner 3); checked by the GK1 wave PR, whose plan output shows `lane=true` without the override
Status: met

## Scenarios

No new scenario. The proof of GK-R3 and GK-R6 is two new VM tests on the lane; scenario files
carry no requirement ids. The three pending handler scenarios are left as they are.

## Note for the owner

All three answered by Roshan on 2026-12-14: the recommended answer stands for each.

1. **Handler scenarios narrowed.** Design §8 says GK1 makes "page-app handler scenarios run for
   real". The three are `pending` at `when.8` because the app page is not listed after page_publish
   on the microVM lane, not because of Landlock. GK1 proves the handler confinement on a 6.18 guest
   with a VM test (GK-R6) and leaves the scenarios pending. Recommended: accept; the listing issue
   stays with its own lane.
2. **Node rollout gap (GK-R8).** The node's `kernel` check compares the file with the pin recorded
   at install, not the pin a new `vam` embeds (node_init.rs:128-180, node_install.rs:460). An
   upgraded node keeps 6.1 and reports "sha256 matches", so design §2 step G and the §6 row
   ("already flag a kernel whose sha256 does not match the pin") do not hold, and after GK2 every
   command there would be refused. Recommended: keep GK-R8 in GK1 (no new flag or field).
3. **CI triggers.** `scripts/assets.pins` is not in the lane's path filter (`scripts/ci/plan.sh`
   `vm_paths`), so wave PRs need `CI: lane=yes`. The release PR comes from `fix/guest-kernel`, so
   it needs the `release` label for the lane gate. Recommended: add `scripts/assets\.pins` to
   `vm_paths` in GK1, and label the release PR `release`.

## Spec changes

| date | requirement | class | approved by | PR | note |
|---|---|---|---|---|---|

## Verification (phase close, 2026-12-14)

Built in VAM PR #476, merged into `fix/guest-kernel` (61c4885). Lane runs on 6.18.65 at 13f6541
(49261045738, 49261042072, 49261046981) against 6.1.155 baseline runs on main 540216c
(49250439977, 49250444251, 49250448796); spec review passed with notes.

- GK-R2: 36 scenarios, 31 pass, 5 red (right reason) on every run, both kernels; VM tests green.
- GK-R3: `GUEST_LANDLOCK_ABI: 7`; a write to `/home/guest` (the tool user's own folder, outside the
  read-write set) gives EACCES, `/tmp` takes one. `/home/guest` replaces the spec's `/var/tmp`
  example, which sits on the read-only root drive.
- GK-R4 (medians of 3): boot to registered 215.3 ms on 6.1, 217.9 ms on 6.18 (+1.2%); golden
  restore 12.0 ms, 10.0 ms; daemon boot to running 415.0 ms, 387.6 ms; bake registered 640 ms,
  670 ms. Golden snapshot write time is noisy on both kernels (1.7 s to 3.6 s).
- GK-R5: the existing golden-key and resume-fallback tests pass; every lane run bakes with
  `cached=false` (the lane starts each run with no golden, so it cannot show a carried-over 6.1 one).
- GK-R6: `RunAppHandler` exit 0, snapshot written, TCP connect refused (`PermissionError`).
- The macOS arm64 release-build job was cancelled twice for lack of a runner; the release PR runs it again.
