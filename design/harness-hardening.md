# Harness hardening, Part 1: root fixes (design)

Status: APPROVED 14 Dec 2026 (coordinator for Roshan, under his overnight go; all recommended answers, Part 1 ships as rc.8). Lane `harness-hardening`, branch `fix/harness-hardening`. Read against VAM `main` at `540216c`. Ships as **rc.8**, together with the guest kernel lane (`fix/guest-kernel`).

## 1. What it solves

The rc.7 tests found four real faults: documents read as "[binary file]" on release-installed nodes, job mode re-runs finished steps (1.29M tokens), background Apply shows false conflicts, and cancelling a queued run answers 500. Part 1 fixes each at its cause, plus the judge cut-off, a todo list shared across threads, and App switch answers that mislead. Scope: [Harness hardening scope](https://claude.ai/artifact/PZcaSRXidVW2svVd5Zq9RE), Part 1.

## 2. How it works

Part 1 is six small, separate fixes. None of them adds a route, a table, a tool or a guest protocol change.

```mermaid
flowchart TD
  subgraph HH1["HH1 Reader in the kit"]
    R1["Release build makes vam-doc (static) and vam-doc-render"] --> R2["Node package carries both, plus the pinned PDFium library"]
    R2 --> R3["vam node init passes them to build-rootfs.sh"]
    R3 --> R4{"Standard base without them?"}
    R4 -->|"yes"| R5["Build fails with a clear message"]
    R4 -->|"no"| R6["Image can read PDF, XLSX, PPTX, images"]
  end
  subgraph HH2["HH2 Job mode and per-thread todos"]
    J0["Session starts for thread T"] --> J1["vamd writes the guest todo file from T's board"]
    J1 --> J2["Loop enters job mode on a long own plan"]
    J2 --> J3["Step done: host adds its id to the finished set"]
    J3 --> J4["Next step = open own steps minus the finished set"]
    J4 -->|"none left"| J5["Back to the main thread with results"]
    J4 -->|"model reopened a finished step"| J6["Not run again; one harness note says so"]
  end
  subgraph HH3["HH3 Apply skips VAM's own files"]
    B1["Compare, Apply, review card"] --> B2{"Path made by VAM?"}
    B2 -->|".vam/, workspace/.vam/, skills/mcp-*/"| B3["Skipped"]
    B2 -->|"user file"| B4["Compared as today"]
  end
  subgraph HH4["HH4 Small fixes"]
    C1["Cancel a queued run"] --> C2["No session yet is normal: 200"]
    D1["Judge reply cut off"] --> D2["Counts as not passed: work goes back once"]
    E1["GET or PUT App switches"] --> E2["Answer adds effective switches and why each is off"]
    F1["Shared App tries pages or a missing connection"] --> F2["Model gets a plain reason"]
  end
```

### Job mode, step by step

```mermaid
sequenceDiagram
  participant M as Model
  participant L as Agent loop (guest)
  participant F as Guest todo file
  L->>F: read open own steps (4 or more)
  L->>L: enter job mode on step 1, finished = {}
  M->>F: todo_write step 1 completed
  L->>L: finished = {1}
  M->>F: todo_write full list again, step 1 back to pending
  L->>F: read open own steps = 1,2,3,4
  L->>L: drop finished -> next is 2
  L-->>M: note: "step 1 is already done and is not run again"
  Note over L: steps 2..4 the same way, then back to main thread
```

### Job step states

```mermaid
stateDiagram-v2
  [*] --> Open
  Open --> Running: picked by the host
  Running --> Finished: marked completed, or text reply
  Running --> Running: missed once (fresh retry)
  Running --> Fallback: missed twice or request failed
  Finished --> Finished: model reopens it (ignored, note sent)
  Fallback --> [*]
  Finished --> [*]
```

## 3. Data

No new tables or columns.

| Item | Type | Who writes it | Change |
|---|---|---|---|
| Job finished set | in-memory list of step ids in the guest loop (`Job`) | guest agent loop | New. Lives only while job mode runs. |
| Guest todo file `workspace/.vam/agent/todos.json` | JSON list, same shape as today | vamd at session start (from the thread's board), then the guest | Now seeded per thread from `run_plans` rows for (Space, thread). An empty board writes `[]`. |
| Node package | tar.gz | release workflow | Adds `vam-doc`, `vam-doc-render`, `share/vam/base/pdfium/` (pinned `libpdfium.so` + its sha256). |

## 4. Interfaces

| Interface | Change | Request | Response | Errors |
|---|---|---|---|---|
| Cancel a run (existing route) | Fixed, same shape | as today | 200 with the run status, also when the run is still queued (no session yet) | unchanged: 403, 404 |
| `GET` and `PUT /v1/apps/{id}/surface` | Two new read-only fields in the answer | unchanged | adds `effective` (the switches a run actually gets, after the show rules) and `off`: list of `{switch, reason}`, e.g. `{"switch":"make","reason":"a shared App can't show pages yet"}` | unchanged |
| Run receipt `review.judge_verdict` | Same values | | a cut-off judge reply now reads as `fail` with the reason "the review was cut off", not `error` | |
| `vam node init` | Kit build passes `VAM_DOC_PATH`, `VAM_DOC_RENDER_PATH`, `VAM_PDFIUM_DIR` | | | fails with "this kit has no document reader" on an old kit |
| `build-rootfs.sh` | Standard base with `--runtime` and no reader is an error, not a warning | | | exit 2 with a clear line; `--no-doc` keeps a dev escape hatch |

No new built-in tool. No new route.

## 5. Permissions and safety

- No permission changes. Cedar stays the gate on every call. The todo file seeding is a host write into the session's own tree, like the plan stub today.
- The board seed copies only the calling thread's steps. Board text stays data (TB rules).
- The finished set can only skip steps. It never runs a step the model did not plan.
- A job runs at most 20 steps (the top of `loop.jobMinSteps`), then goes back to the main thread with the results so far.
- The App switch answer only reports. The switch rules themselves (AS-R9, AS-R22, AS-R25) stay as they are.
- Judge output cap goes from 512 to 1024 tokens. Per-task and per-run judge caps stay the same, so cost stays bounded.
- Receipt: no new lines in Part 1.

## 6. Failure paths

| Case | What happens |
|---|---|
| Guest crash or park during job mode | The finished set is lost with the guest. On resume the loop reads the todo file again; completed steps stay completed. Worst case: a step the model reopened before the crash runs once more. |
| Board read fails at session start | The session still starts, with an empty todo file, and a warning is logged. |
| Thread deleted while a session runs | Nothing new: the seed happened at start; the board write path refuses as today. |
| Space deleted | Nothing new. |
| Old kit with no reader on `vam node init` | Init stops with a clear message and the kit version to get. |
| PDFium library sha mismatch | Image build fails, naming the file. |
| Cancel while the run is starting a session | Cancel answers 200; the session start sees the run cancelled and stops (as today). |
| Judge call fails or times out (not cut off) | Unchanged: the run finishes as without the judge (JA-R27). |

## 7. What it changes in existing designs

| Existing piece | Effect |
|---|---|
| Release artifacts (`design/release-artifacts.md` §, node package row) | **Extends**: three more items in the node package. Approved as a "Your choice" row in the scope. |
| Job mode LV-R21, LV-R23 (`spec/features/ledger-views/3-job-mode.md`) | **Deviates**: a step the host finished is never open again. Approved in the scope. |
| Judge JA-R25, JA-R27 (`spec/features/judge-advisor/3-judge.md`) | **Deviates**: a cut-off reply is `fail`, not `error`. Approved in the scope. |
| App switches AS-R9, AS-R22 answers (`spec/features/app-switches/`) | **Extends**: the answer shows effective switches. Approved in the scope. |
| Task board (`spec/features/task-board/`) | **Builds on**: the board seeds the guest file. Board rules unchanged. |
| Background compare (`vam-storage/src/three_way.rs`) | **Extends**: skips `skills/mcp-*/` as well as `.vam/`. |
| Cancel route | **Builds on**: bug fix, same shape. |
| Guest image | **Builds on**: one rebuild, shared with the guest kernel lane. |

Nothing here is a new deviation beyond what the scope already approved.

## 8. Phases

All four can be built in parallel on branches off `fix/harness-hardening`.

| Phase | Outcome | Size | Depends on |
|---|---|---|---|
| HH1 Reader in the kit | A node installed from a release reads PDF, XLSX, PPTX and images | S | none |
| HH2 Job mode and per-thread todos | Each job step runs once; each thread sees only its own todo list | M | none |
| HH3 Apply skips VAM's files | Apply on an untouched Space merges with zero conflicts | S | none |
| HH4 Small fixes | Cancel queued = 200, judge cut-off = not passed, App switches answer honest, plain reasons for pages and missing connections | M | none |
| rc.8 release | Part 1 + guest kernel lane on main, one guest image rebuild | S | HH1-HH4, GK lane |

Parts 2 to 5 (node check, spend limit, live check, benchmark and `standard` profile) get their own design pages next, in the same lane, after rc.8.

## 9. Questions

1. **Release Part 1 from the lane branch as rc.8, then keep the lane open for Parts 2 to 5 and release them later?** This means two release PRs from one lane. Recommended: yes (needs an answer by name; it bends the one-release-per-lane rule).
2. **Seed the todo file per thread from the board, rather than give each thread its own file path?** Recommended: seed from the board. It needs no Cedar path or guest change, and the board is already per thread.
3. **Ship PDFium inside the node package, rather than download it during `vam node init`?** Recommended: ship it. Node init then needs no extra network, and the release pins it.
4. **Raise the judge cap to 1024 tokens as well as counting a cut-off as not passed?** Recommended: yes. Both are cheap and bounded by the per-run judge cap.
5. **Hard cap of 20 steps per job?** Recommended: yes. It matches the top of `loop.jobMinSteps`; the board itself allows 50.

## 10. Please confirm

Please confirm this design and the five phases, so the lane branch can be cut and the HH1 to HH4 specs written.
