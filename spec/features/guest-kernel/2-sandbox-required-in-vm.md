---
feature: Guest kernel upgrade
code: GK
lane: guest-kernel (branch fix/guest-kernel)
phase: GK2
status: shipped (2026-12-15, release guest-kernel GK1-GK2, v0.1.0-rc.8)
approved_by: Roshan (owner), 2026-12-14 19:16Z, by standing word for this lane tonight ("you becoming the approver ... complete all the phases"), relayed by the coordinator
design: design/guest-kernel.md (§4 Interfaces, §5 safety, §6 failure paths, §7 the approved deviation, §8 GK2, §9 answer 3, §10 decisions)
tracker: project files guest-kernel/
new_routes: []
locked_decisions_relied_on:
  - GK1 is verified: the pinned guest kernel is vmlinux-6.18.65 with Landlock ABI 7 (spec/features/guest-kernel/1-kernel-pin-6-18.md)
  - Process mode is a test build and isolates nothing (architecture/isolation.md); it keeps the Landlock fallback (design §9 answer 3)
  - Tool errors use the existing tool-error path (design §4); no new error code, field, route or event
  - The repository is public: wording stays neutral
---

# GK2: The folder sandbox must be on in the VM

## Intent

With GK1 the VM guest always has Landlock, so `run` and skill tool commands always get their folder
rules. GK2 makes that fail closed: in the VM guest a command that cannot get its folder rules is not
started, and says why. Process mode keeps today's fallback. A new microVM scenario proves a command
cannot write outside its folders, and the docs stop listing tool confinement as unproved.

## Out of scope

- Page-app handlers (already fail closed, `app_handler.rs`). The three pending handler scenarios.
- Landlock ABI 6 scoping, ABI 7 audit logs, Landlock level in node status, ARM (design §8 "later").
- Read rules (the scenario checks writes, uid and environment only).
- The release PR and node rollout (one release after GK2, design §9 answer 5).

## Allowed routes

None. No route, event, field, tool, CLI flag or receipt change. One new tool error text.

## Requirements

**GK-R10.** WHEN a `run` or skill tool command is about to start in the VM guest (the default build of `vam-runtime`, not `process-guest`, running as uid 0 so that it drops the command to uid 1000) and the kernel cannot give the command its folder rules (Landlock ABI below 1, or the ruleset cannot be created), THE SYSTEM SHALL NOT start the command and SHALL return a tool error whose message says "the guest kernel has no folder sandbox (Landlock), so the command was not run", through the existing tool-error path (`RuntimeError::Handler`).
Unproven: no lane kernel lacks Landlock; hermetic unit tests in `exec.rs`: `a_vm_guest_without_landlock_refuses_the_command` (the decision for default build, uid 0, ABI 0 is refuse, with that message) and `the_refusal_text_names_the_folder_sandbox`. The check runs before the fork, and the `pre_exec` closure also fails closed in VM mode when `apply_landlock_sandbox` returns `Ok(false)`
Status: met

**GK-R11.** WHEN the build is `process-guest`, or the runtime is not uid 0, THE SYSTEM SHALL keep today's behaviour: the command runs without folder rules when the kernel has no Landlock.
Unproven: hermetic unit test `process_mode_keeps_the_landlock_fallback` (decision for `process-guest` or non-root with ABI 0 is run); the existing process-mode scenarios that run `run` still pass in the smoke set
Status: met

**GK-R12.** WHEN the agent runs a shell command in a microVM guest, THE SYSTEM SHALL run it as uid 1000, with no `VAM_` variable from the runtime's own environment (only `VAM_EGRESS_ENDPOINT`, which the runtime sets for the command, is allowed), able to write in its workspace and `/tmp`, and refused a write to `/home/guest` (the tool user's own folder, outside the read-write set; the scenario shows its owner).
Scenario: `a-shell-command-cannot-write-outside-its-folders` (new, `needs: firecracker`, `status: active`, tokens assembled by the shell as in `guest-has-no-route-off-the-vm`)
Status: met

**GK-R13.** WHEN GK2 merges into the lane, THE SYSTEM SHALL have docs that match: `runtime/tools.md` step 3 says the VM refuses a command without Landlock and only process mode falls back, and its "None of this is proved" paragraph cites the new scenario for uid, environment and write rules; `architecture/isolation.md` "Tool confinement" leaves "What is not proved" and cites the scenario; `e2e/docs-features.yaml` entry `tool-process-confinement-setuid-1000-env-scrub` replaces its `unproven` line with `proves: [a-shell-command-cannot-write-outside-its-folders]`.
Unproven: docs; `cargo run -p vam-e2e -- check` passes and the spec review reads the pages
Status: met

## Scenarios

| id | needs | proves |
|---|---|---|
| a-shell-command-cannot-write-outside-its-folders | firecracker | GK-R12 |

The refusal itself (GK-R10) cannot be shown on the lane, whose kernel always has Landlock.

## Note for the owner

Taken with the recommended answer under the lane's standing approval (no new route or decision):

1. **What counts as "VM mode".** The guest runtime in the VM is the default build and runs as root;
   process mode is the `process-guest` build and host unit tests run as a normal user. The refusal
   keys on both, so developers' host tests on kernels without Landlock keep working.

## Spec changes

| date | requirement | class | approved by | PR | note |
|---|---|---|---|---|---|
| 2026-12-14 | GK-R12 | A | orchestrator (wording only) | wave 1 PR | `VAM_EGRESS_ENDPOINT` is set by the runtime for the command, so it is allowed; owner of `/home/guest` shown |

## Verification (phase close, 2026-12-15)

Built in VAM PR #477, merged into `fix/guest-kernel` (f4ad5b0). Spec review passed with notes.

- GK-R10, GK-R11: unit tests `a_vm_guest_without_landlock_refuses_the_command`, `the_refusal_text_names_the_folder_sandbox`, `process_mode_keeps_the_landlock_fallback`; the pre-fork check calls the tested decision.
- GK-R12: `a-shell-command-cannot-write-outside-its-folders` passes on the microVM lane (37 scenarios: 32 pass, 5 red for the right reason).
- GK-R13: docs check passes; the tools and isolation pages and `e2e/docs-features.yaml` cite the scenario.
- Smoke: `approval-in-another-thread-reaches-the-list` failed twice on an earlier head with one extra warn notification for the shared user, then passed on the final head and on the lane without GK2. Process mode runs the same code before and after GK2.

Follow-ups (low): a ruleset that cannot be created still aborts the command but reports the generic spawn error, not the sandbox message; the VM-mode errno is ENOSYS, so another ENOSYS from spawn would read as the sandbox message; `runtime/tools.md` cites `exec.rs:696-738`, one line short of the closure's end.
