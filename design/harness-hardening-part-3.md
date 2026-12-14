# Harness hardening, Part 3: spend limit (design)

Status: APPROVED 14 Dec 2026 (coordinator for Roshan, under his overnight go; all recommended answers). Lane `harness-hardening`, branch `fix/harness-hardening`. Read against VAM `main` at `540216c`. Comes after rc.8.

## 1. What it solves

One rc.7 run burned 1.29M tokens and nothing stopped it. No run has a token ceiling today. Part 3 adds one: a ceiling per run, a smaller one per job step, a clean stop and a receipt line. Scope: [Harness hardening scope](https://claude.ai/artifact/PZcaSRXidVW2svVd5Zq9RE), Part 3.

## 2. How it works

```mermaid
flowchart TD
  S["Run starts"] --> H["Harness resolves loop.maxRunTokens and loop.maxStepTokens"]
  H --> C["Each model call goes through vamd"]
  C --> U["vamd adds the call's tokens to the run's total (run_models)"]
  U --> Q{"Run total at or over the ceiling?"}
  Q -->|"no"| NEXT["Call served"]
  Q -->|"yes, before the call"| D["vamd refuses the call: typed denial QUOTA, 'run token ceiling reached'"]
  D --> G["Guest ends the run: failed with a clear message"]
  G --> RC["Receipt: spend.ceiling_hit = run"]
  J["Job step running"] --> JQ{"Step tokens over maxStepTokens?"}
  JQ -->|"yes"| JF["Step counts as missed; job falls back to the main thread (LV-R24)"]
  JF --> RC2["Receipt: spend.ceiling_hit = step"]
```

```mermaid
sequenceDiagram
  participant G as Guest loop
  participant V as vamd inference proxy
  participant DB as run_models
  participant P as Model provider
  G->>V: model call
  V->>DB: SUM(prompt+completion) for this run
  alt under the ceiling
    V->>P: forward
    P-->>V: reply + usage
    V->>DB: add usage
    V-->>G: reply
  else at or over
    V-->>G: refused, QUOTA, "run token ceiling reached"
    G->>G: end run, failed, message to the person
  end
```

The logic:

1. The run ceiling is enforced by vamd, which already counts every call in `run_models`. The guest cannot raise it.
2. The check happens before a call. A call already in flight finishes, so a run can go over by at most one call.
3. The step ceiling is counted by the guest loop, which knows the step. Hitting it is a missed step (the existing job fallback).
4. Advisor, judge and helper calls count toward the run ceiling. Memory embedding calls do not (they are not the run's model work).

## 3. Data

| Item | Type | Who writes it | Change |
|---|---|---|---|
| `loop.maxRunTokens` | harness switch, u32, 0 = off | run creator (raw harness); profile default | New. Default 2,000,000 in every profile. |
| `loop.maxStepTokens` | harness switch, u32, 0 = off | same | New. Default 300,000. Only read in job mode. |
| `ReceiptSpend.ceiling_hit` | proto string: `""`, `run`, `step` | vamd (run, from its own refusal), guest report (step) | New field 5. |

No new table. The run total is a sum over existing `run_models` rows.

## 4. Interfaces

| Interface | Change |
|---|---|
| Harness (`inputs.harness`) | Two new switches under `loop`. Range 0 or 100,000 to 50,000,000 (run) and 0 or 20,000 to 5,000,000 (step). Out of range: 400 naming the switch, as today. |
| Inference proxy refusal | Typed denial, reason `QUOTA`, message "run token ceiling reached (N of M tokens)". No new error kind. |
| Run outcome | `FAILED` with message "Stopped: this run reached its token ceiling of M tokens." |
| Receipt | `spend.ceilingHit`. |
| Shared App runs | An App key can't send raw harness (AS-R32), so App runs get the profile defaults. |

## 5. Permissions and safety

- Only the run's creator sets the switches, through the raw harness, as for the other loop switches.
- The ceiling only stops work. It never grants anything.
- 0 turns the ceiling off. A profile never ships with 0.
- The refusal is a typed denial, so it shows in gap notes and the ledger like other denials.

## 6. Failure paths

| Case | What happens |
|---|---|
| vamd can't read the run total (DB busy) | The call is served (fail open for one call) and a warning is logged; the next call checks again. |
| Guest crash, resume | The total is on the host, so it carries across sessions. |
| Run cancelled | Nothing new. |
| Ceiling hit while waiting for an approval | The run is parked, no model calls; it stops on the next call after resume. |
| Old guest (no step ceiling support) | The run ceiling still holds; the step ceiling is skipped. |

## 7. What it changes in existing designs

| Existing piece | Effect |
|---|---|
| Harness switches (`vam-spec/src/harness.rs`) | **Extends**: two switches. Approved in the scope ("one new switch" with a job-step ceiling). |
| Profile digests | **Extends**: every profile's digest changes (new defaults). Profile versions go to 0.1.2. |
| Inference proxy (`brokers.rs`) | **Extends**: a check before forwarding. |
| Receipt `ReceiptSpend` | **Extends**: one field. Approved in the scope. |
| Job mode LV-R24 | **Builds on**: a step over its ceiling is a missed step. |

## 8. Phases

| Phase | Outcome | Size | Depends on |
|---|---|---|---|
| HH7 Spend limit | A runaway run stops at its ceiling with a clear message and a receipt line; a runaway job step falls back | S | HH2 (job mode fix) |

## 9. Questions

1. **Defaults of 2M tokens per run and 300k per job step?** Recommended: yes. The 1.29M run would still have finished; tell me if you want it tighter (for example 1M).
2. **Fail open for one call when the total can't be read?** Recommended: yes, so a busy database doesn't fail runs; it is logged.
3. **Count advisor, judge and helper calls, but not memory embeddings?** Recommended: yes.

## 10. Please confirm

Approved. Next: /spec for phase HH7.
