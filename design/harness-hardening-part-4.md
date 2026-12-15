# Harness hardening, Part 4: live check (design)

Status: APPROVED 14 Dec 2026 (coordinator for Roshan, under his overnight go; all recommended answers). Lane `harness-hardening`, branch `fix/harness-hardening`. Read against VAM `main` at `540216c`. Comes after rc.8.

## 1. What it solves

Most harness switches were only ever tested with a pretend model on a dev-built node (469 of 613 scenarios mock the model). Job mode passed its scenario and looped with a real model. Part 4 adds a live check: each switch once, with a real model, on a node installed from the release kit, run by hand before a release. A switch is "ready" only after it passes. Scope: [Harness hardening scope](https://claude.ai/artifact/PZcaSRXidVW2svVd5Zq9RE), Part 4.

## 2. How it works

```mermaid
flowchart TD
  K["Release candidate kit"] --> I["Install a node from the kit (Mac Lima or a test host)"]
  I --> NC["vam node check must pass (Part 2)"]
  NC --> L["scripts/live-check.sh"]
  L --> LIST["Reads e2e/live-checks.yaml: one entry per switch"]
  LIST --> RUN["Runs each entry once with the real model: vam-e2e run --live"]
  RUN --> CAP{"Spend so far over the cap (about 1 USD)?"}
  CAP -->|"yes"| STOP["Stop, report what ran"]
  CAP -->|"no"| RES["Pass or fail per switch"]
  RES --> REP["Report file: bench/live/<version>.json + short Markdown"]
  REP --> READY{"Switch passed?"}
  READY -->|"yes"| R1["Marked ready for this version"]
  READY -->|"no"| R2["Stays experimental; release notes say so"]
  RUN --> REC["Replies recorded"]
  REC --> MOCK["Real replies become the scenario mocks for switches that failed live"]
```

The logic:

1. The live check reuses the scenario runner (`vam-e2e`) with a `model` block that names a real catalog endpoint. No second harness.
2. `e2e/live-checks.yaml` lists each switch to prove and the scenario that proves it: job mode, loop detection, tool search, judge, advisor, triage, capability map, document reading.
3. A spend cap stops the run (reads `GET /v1/node/model-usage` between entries). Default 1 USD.
4. Each live run records the model's replies. For any switch whose scenario passed with a mock but failed live, the recorded replies replace the hand-written mock.
5. A switch is "ready" when its live entry passed for that version. The release notes list ready and experimental switches.

## 3. Data

| Item | Type | Who writes it | Change |
|---|---|---|---|
| `e2e/live-checks.yaml` | YAML list: `{switch, scenario, harness}` | developers | New. |
| `bench/live/<version>.json` | JSON report: per entry pass/fail, tokens, cost, model | the script | New, committed in the release PR. |
| Recorded replies | mock script files under `scripts/bench/mock-scripts/live/` | the script | New. |

No table, route or proto change.

## 4. Interfaces

| Interface | Change |
|---|---|
| `scripts/live-check.sh --kit <dir> --model <catalog id> [--cap-usd 1] [--only <switch>]` | New script. Needs a node installed from the kit and a model key in the node's records. |
| `vam-e2e run --live` | New flag: run with the scenario's real `model` block, record replies, never mock. |
| Release skill and checklist | One new step before `/release`: run the live check, attach the report. |

## 5. Permissions and safety

- Runs on Roshan's Mac or a test host with his model key. Containers have no key and no KVM, so threads prepare it but cannot run it.
- The spend cap is enforced by the script; the run ceiling (Part 3) is a second stop.
- Recorded replies are checked for secrets (the same refused-names scan the repo uses) before they are committed.
- Paid runs need Roshan's word each time (project rule). The about-1-USD budget per release is already approved.

## 6. Failure paths

| Case | What happens |
|---|---|
| Node check fails | The script stops before any paid call and prints the check. |
| Model endpoint down | Entry marked `error`, not `fail`; the script goes on. |
| Cap reached mid-list | Stops; the report lists what did not run. |
| A switch fails live | It stays experimental; release can still go ahead (it is not default-on). |

## 7. What it changes in existing designs

| Existing piece | Effect |
|---|---|
| Benchmark runner (`design/benchmark.md`) | **Builds on**: same runner and `model` block. |
| Scenario mocks | **Extends**: some mocks are replaced by recorded real replies. |
| Release process (`/release` skill) | **Extends**: one manual step. |
| "Ready" status of switches | **New rule**, approved in the scope. |

## 8. Phases

| Phase | Outcome | Size | Depends on |
|---|---|---|---|
| HH8 Live check | `scripts/live-check.sh` runs every switch once with a real model on a kit-installed node, writes a report, and real replies replace the failing mocks | M | HH5 (node check), HH7 (ceiling) |

The first paid live run happens on Roshan's Mac with his go.

## 9. Questions

1. **Live check stays a manual step before a release, not CI?** Recommended: yes, as the scope said.
2. **Model for the live check: `vmc/squrl-beast` (needs its model record), else the current main model?** Recommended: `vmc/squrl-beast`.
3. **A switch that fails live blocks only its own "ready" mark, not the release?** Recommended: yes.

## 10. Please confirm

Approved. Next: /spec for phase HH8.
