# Design: guest kernel upgrade (Landlock)

Lane `fix/guest-kernel` in VAM. Status: **approved** by Roshan, 14 Dec 2026, with all recommended answers.

## 1. What it solves

Our pinned guest kernel (6.1.155) is built without Landlock, the Linux feature that keeps a process inside its folders. So shell commands and skill tools in the VM are limited only by a low-privilege user and a syscall filter, with no folder limit, and page-app handlers refuse to run on our nodes. Moving to Firecracker's 6.18 kernel turns the folder sandbox on, and then we make `run` refuse to start without it.

## 2. How it works

```mermaid
flowchart TD
  A[scripts/assets.pins: 6.1.155 -> 6.18.65] --> B[CI fetches kernel, checks sha256]
  B --> C[microVM CI job boots guest on 6.18]
  C --> D{Scenarios green? boot and restore time OK?}
  D -- no --> E[stay on 6.1, report what broke]
  D -- yes --> F[Phase 1 merged into lane]
  F --> G[Node rollout: new vamd + vam node init fetches 6.18]
  G --> H[Golden key includes kernel hash, so the node rebakes golden automatically]
  H --> I[Guest now reports Landlock ABI 7]
  I --> J[Phase 2: run and skill tools refuse in the VM if Landlock is missing]
  J --> K[Docs say what is true; new scenario proves the folder limit]
```

How a tool command starts after both phases:

```mermaid
sequenceDiagram
  participant Agent as Agent loop (guest)
  participant Exec as run / skill tool (guest)
  participant K as Guest kernel 6.18
  Agent->>Exec: start command
  Exec->>K: probe Landlock ABI
  alt ABI >= 1 (always true on 6.18)
    Exec->>K: limits, Landlock folder rules, seccomp, drop to uid 1000
    K-->>Agent: command runs inside its folders
  else ABI missing (old kernel, VM mode)
    Exec-->>Agent: refused with a clear reason, nothing ran
  end
  Note over Exec: Process mode (local dev, mock model only) keeps today's fallback
```

## 3. Data

No new tables or fields. The receipt already records the kernel digest (`kernelDigest`), so receipts will show the new kernel with no change.

## 4. Interfaces

- No new API routes, no new protocol, no new tool.
- `scripts/assets.pins`: `KERNEL_NAME`, `KERNEL_URL`, `KERNEL_SHA256` change to the 6.18.65 build. The URL moves from the `v1.15` prefix to the dated prefix `20261209-90f750c9a2cf-0` (a fixed object, not "latest").
- Phase 2: `run` and skill tools gain one refusal reason: "the guest kernel has no folder sandbox (Landlock), so the command was not run". It uses the existing tool-error path, so the app shows it like other refusals.

## 5. Permissions and safety

- After phase 1, every command in the VM gets folder rules (write only in its workspace and temp folders, read-only for system and skill folders, everything else denied), plus the existing limits, syscall filter and uid drop.
- Page-app handlers get their no-network rule (needs Landlock ABI 4, 6.18 has 7) and stop refusing.
- Phase 2 makes the sandbox fail closed in the VM: no Landlock means no command. Process mode stays as it is because it is dev-only (mock model only).
- Repo wording stays neutral (the repo is public).

## 6. Failure paths

| Case | What happens |
|---|---|
| 6.18 breaks a scenario in CI | Phase 1 does not merge; we stay on 6.1 and report the failing piece. |
| Boot or restore much slower | Measured in phase 1 against 6.1. Over the limit (see Q2) goes back to you before merge. |
| Node upgraded but still has the old kernel file | `vam node init` / node status already flag a kernel whose sha256 does not match the pin. Phase 2 then refuses commands, with a clear reason, instead of running them unsandboxed. |
| Run parked (suspended) on 6.1 | The golden key changed, so resume falls back to a normal boot (existing "suspend fell back" note). Work is not lost, only the fast resume. |
| Golden snapshot from 6.1 | Its key contains the kernel hash, so it is not used; the node bakes a new one on first start. |

## 7. What it changes in existing designs

| Item | Mark |
|---|---|
| Kernel pin in `scripts/assets.pins` | builds on (same file, same checks) |
| Golden key and suspend resume | builds on (already keyed on kernel hash) |
| Landlock code in `vam-runtime` (`landlock.rs`, `exec.rs`) | builds on (already supports ABI 1 to 7; just gets a kernel that has it) |
| `run` falls back when Landlock is missing (VM mode) | **deviates (approved).** It becomes a refusal, since 6.18 always has it. |
| Docs `runtime/tools.md` and `architecture/isolation.md` | extends (say the pinned kernel has Landlock and the VM refuses without it; move tool confinement to "proved" once the scenario passes) |

## 8. Phases

1. **GK1 Move the kernel pin to 6.18.** Pin and URL change, microVM CI green, boot and restore time measured against 6.1, page-app handler scenarios run for real (they skip today). Size **S**. Depends on nothing.
2. **GK2 Sandbox must be on in the VM.** `run` and skill tools refuse without Landlock in VM mode, new scenario proves a command cannot write outside its folders, docs corrected. Size **S**. Depends on GK1.

Later, tracked (not in this lane): ARM nodes on the 6.18 ARM build; use Landlock ABI 6 to stop tool processes signalling the agent process or reaching its abstract sockets; Landlock audit logs (ABI 7) on the receipt; show the guest's Landlock level in node status.

## Benefits of 6.18 over 6.1

| Benefit | Why it matters |
|---|---|
| Folder sandbox works (Landlock ABI 7) | `run` and skill tools stay inside their folders. |
| Page-app handlers work | They need the Landlock network rule (6.7+); today they refuse on our nodes. |
| Supported until at least June 2028 | Firecracker ended 6.1 guest support on 2 Sept 2026. |
| Two years of kernel fixes | Fewer known bugs and security issues in the guest. |
| Same kernel published for ARM | Ready for ARM nodes later with no extra kernel work. |
| Room to grow | Signal and socket scoping (ABI 6) and audit logs (ABI 7) for later phases. |

## 9. Questions

1. **Go to 6.18, not a middle version like 6.6 or 6.12?** Recommended: **6.18**. It is the only newer guest kernel Firecracker supports and publishes. 
2. **How much slower may boot and restore get before we stop?** Recommended: up to 20% slower on the CI benchmark is fine; more comes back to you.
3. **Should `run` refuse in the VM when Landlock is missing (phase 2)?** Recommended: **yes**, process mode keeps the fallback. 
4. **Include ARM in this lane?** Recommended: **no**, keep it on the later list; node init only supports x86_64 today.
5. **One release for both phases?** Recommended: **yes**, one release PR to main after GK2, then one node rollout (new vamd + `vam node init`).

## 10. Decisions

Approved 14 Dec 2026: target 6.18; up to 20% slower boot and restore is acceptable; `run` refuses without Landlock in VM mode; ARM later; one release PR for both phases, then one node rollout.
