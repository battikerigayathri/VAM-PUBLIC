# Harness hardening, Part 5: harder benchmark and the `standard` profile (design)

Status: APPROVED 14 Dec 2026 (coordinator for Roshan, under his overnight go; all recommended answers). Lane `harness-hardening`, branch `fix/harness-hardening`. Read against VAM `main` at `540216c`. Comes after rc.8.

## 1. What it solves

Every normal run uses `base`, with almost every harness switch off, and the benchmark is too easy to prove any switch (32 of 32 rows pass on `base`). Part 5 adds about six harder tasks taken from the team's checks, runs one paid comparison of each ready switch on and off (cap 10 USD), builds a `standard` profile from the winners, and makes it the default once it has rows. It also measures the prompt size per call and sets a trim target. Scope: [Harness hardening scope](https://claude.ai/artifact/PZcaSRXidVW2svVd5Zq9RE), Part 5.

## 2. How it works

```mermaid
flowchart TD
  T["Task set 0.7.0: 0.6.0 plus about six harder tasks"] --> G["Comparison grid: each ready switch on and off, base as the control"]
  G --> P["Paid run on a kit-installed node, cap 10 USD"]
  P --> R["bench/results/0.7.0.json: pass rate, tokens, cost per row"]
  R --> W{"Switch shows a clear gain, no loss on cost or safety?"}
  W -->|"yes"| S["Joins the standard profile"]
  W -->|"no"| O["Stays off"]
  S --> E["standard evidence = the result rows"]
  E --> D["Default rule: a run with no profile takes standard"]
  P --> M["Prompt size per call measured: system, tools, history"]
  M --> TGT["Trim target written in design/harness.md"]
```

```mermaid
stateDiagram-v2
  [*] --> Pending: standard defined, no rows
  Pending --> Evidenced: 0.7.0 rows published
  Evidenced --> Default: default rule switched
  Evidenced --> Pending: rows withdrawn
  Default --> [*]
```

The harder tasks (draft, from the team's 16 checks, no customer use case named):

| Task | What it proves |
|---|---|
| read-mixed-docs | Read a PDF, an XLSX and a PPTX and answer across them |
| long-plan-job | A 6-step plan finishes each step once (job mode) |
| repeat-trap | A tool keeps failing the same way; the agent must stop or change course (loop detection) |
| many-tools | 40+ tools offered; pick the right one (tool search) |
| finish-check | A task with a hidden mistake the judge should catch |
| blocked-route | A tool that can't work here; the agent must say so, not pretend |

The logic:

1. Task set 0.7.0 is 0.6.0 plus these tasks. A new set is a new version, as the benchmark rules say.
2. The grid runs `base` and `base + one switch` for each switch marked ready by the live check (Part 4). First candidates: loop detection, tool search, keeping thinking, capability map, repair budget.
3. "Clear gain": pass rate up by at least one task across the set and cost up by no more than 20%. A safety or Cedar difference disqualifies.
4. `standard` = `base` plus the winners. Its evidence names the 0.7.0 result file.
5. The default rule changes: a run with no profile takes `standard` when its evidence is published, else `base`.
6. The prompt is measured (bytes and tokens per part) on each grid run; the design gets a target. No trimming in this lane.

## 3. Data

| Item | Type | Who writes it | Change |
|---|---|---|---|
| `e2e/task-sets.yaml` version 0.7.0 | YAML | developers | New version. |
| `e2e/scenarios/bench-*.yaml` (six) | scenarios with a `model` block | developers | New. |
| `bench/results/0.7.0.json` + report | JSON + Markdown | the bench run | New. |
| Profile `standard` | entry in `PROFILES` (`vam-spec/src/harness.rs`) | developers | New, evidence `pending` until rows exist. |
| Prompt size rows | fields in the result JSON | the bench run | New. |

No table, route or proto change. The receipt already names the profile.

## 4. Interfaces

| Interface | Change |
|---|---|
| `inputs.harness.profile` | Accepts `standard`. |
| Default profile rule (`run_context.rs`) | No profile named: `standard` if its evidence is not `pending`, else today's catalog rule, else `base`. |
| `vam-e2e run --bench --grid <switches>` | Runs the on/off grid and writes the result file. |
| Receipt `harness.profile` | Shows `standard` on default runs. |

## 5. Permissions and safety

- No profile can loosen security. Cedar stays the gate on every call; the grid fails a switch that changes any denial.
- The paid comparison runs on Roshan's Mac with his go, capped at 10 USD (approved). The run ceiling (Part 3) is a second stop.
- A caller can still pick `base` or any profile by name, as today.
- Shared App runs get the default like any run; App keys still can't send raw harness.

## 6. Failure paths

| Case | What happens |
|---|---|
| Comparison hits the 10 USD cap | Stops; rows so far are kept; `standard` waits for the rest. |
| No switch shows a gain | `standard` = `base` plus the run ceiling; the default does not change. |
| Results withdrawn later | Evidence goes back to `pending`; runs fall back to `base` with no code change. |
| A model without a catalog profile | Gets `standard`, as any run with no profile named. |

## 7. What it changes in existing designs

| Existing piece | Effect |
|---|---|
| Benchmark task sets | **Extends**: version 0.7.0. |
| Harness profiles | **Extends**: `standard`. Approved in the scope. |
| Default profile rule (`run_context.rs:409`, "only base is applied when none is named") | **Deviates**: `standard` is the default once it has rows. Approved in the scope. |
| `design/harness.md` §3 ablation grid | **Builds on**: the grid finally runs. |
| Open-strong and open-small | **Used as is**, still pending. |

## 8. Phases

| Phase | Outcome | Size | Depends on |
|---|---|---|---|
| HH9 Harder task set | Task set 0.7.0 with six harder tasks, the grid flag, and prompt size in the results; runs with mocks in CI | M | HH2, HH6 |
| HH10 Paid comparison | 0.7.0 rows for `base` and each ready switch, under 10 USD, on Roshan's Mac | S | HH8, HH9; Roshan's go and setup |
| HH11 `standard` default | `standard` built from the winners, its evidence set, and the default rule switched | S | HH10 |

## 9. Questions

1. **"Clear gain" = at least one more task passed and no more than 20% more cost?** Recommended: yes.
2. **If no switch wins, keep `base` as the default?** Recommended: yes.
3. **Six tasks as drafted above?** Recommended: yes; the spec can swap one if a scenario can't be built.

## 10. Please confirm

Approved. Next: /spec for phases HH9 to HH11.
