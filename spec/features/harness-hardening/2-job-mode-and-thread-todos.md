---
feature: harness hardening
code: HH
lane: harness-hardening (branch fix/harness-hardening)
phase: HH2
title: Job mode runs each step once; each thread starts with its own todo list
status: shipped (2026-12-15, release harness-hardening HH1-HH4, v0.1.0-rc.8)
verified: 2026-12-14 (W0 #479, W1 #482, W2 #484; scenarios a-step-the-model-reopens-is-not-run-again, each-thread-starts-with-its-own-todo-list green on the lane at 2c94bdb)
approved_by: coordinator for Roshan (overnight go-ahead, msg 2026-12-14 19:16Z), 2026-12-14 19:24Z, with the recommended golden-image answer
design: design/harness-hardening.md (sections 2 HH2 and its two diagrams, 3 rows 1 and 2, 5 bullets 2 to 4, 6 rows 1 and 2, 7 rows 2 and 5, 8 row HH2, question 2 and 5)
scope: https://claude.ai/artifact/PZcaSRXidVW2svVd5Zq9RE (Part 1; "Your choice" row: LV-R21 finished-step rule, approved by Roshan 2026-12-14 19:14Z)
tracker: project files harness-hardening/
new_routes: []
changed_routes: []
proto_changes: []
locked_decisions_relied_on:
  - H1 (Roshan, 2026-12-09): job mode for long tasks, off by default, raw harness only (unchanged here).
  - T1 (Roshan, 2026-12-09): run_plans is the thread's board, keyed (Space, thread, step); board text is data.
  - Harness decision 6: Cedar gates every call; the host seed is a host write into the session's own tree, not a guest call.
  - Scope "Your choice" (Roshan, 2026-12-14): a step the host finished is never open again in job mode (deviates LV-R21, LV-R23).
---

# HH2: Job mode runs each step once; each thread starts with its own todo list

Notes: read against VAM `fix/harness-hardening` at `ffcdfa2` (= main `540216c` + design). "The
loop" is `run_react_loop` in `crates/vam-runtime/src/agent.rs` (job paths at about lines 1784-1870
and `next_job_step` at 4111); the pure parts are `crates/vam-runtime/src/job_mode.rs`. The guest
todo file is `workspace/.vam/agent/todos.json` (guest path `/mnt/drive9/workspace/...`). Session
start is `handle_create_session` in `crates/vam-orchestrator/src/manager.rs`, which calls
`WorkspaceManager::materialize` (`crates/vam-storage/src/workspace.rs:655`); the board is
`crates/vam-orchestrator/src/task_board.rs` (`scope_for_session`, `read_board`).

## Intent

Two root fixes from the rc.7 tests. In job mode the host now remembers which steps it finished, so
a model that writes its whole list back with an old step marked pending cannot send the loop
round again (the 1.29M-token loop). And the guest todo file, which today travels with the Space and
so leaks one thread's plan into another, is written by vamd at session start from the run's own
thread board.

## Out of scope

- Turning job mode on by default, or any change to `loop.jobMode` / `loop.jobMinSteps` (H1).
- A per-thread file path, a Cedar path change, or any guest protocol change (design question 2).
- Keeping the finished set across a guest crash, park or resume (design section 6 row 1).
- Re-seeding the file during a session (a steer, a hand-off tick or a colleague's answer that
  changes the board while the session runs reaches the guest as today, not through the file).
- Board changes: no new table, column, state, event or route. The thread read is unchanged.
- The receipt: no new line (`review.jobCalls` stays as LV-R27).
- Job requests on the helper role's model, the `jobMode {steps, fellBackAt}` receipt block (LV3 follow-ups).

## Allowed routes

None. No route is added or changed.

## Requirements

### Job mode: the finished set

**HH-R20** WHEN job mode is running THE SYSTEM SHALL keep, in the loop's job state only, the set
of step ids it has finished (a step completed or canceled on the todo list, as LV-R23 reads it),
adding the current step's id each time it moves on from a finished step.
Proves: Unproven (unit test: vam-runtime::job_mode::tests::finished_steps_are_remembered)
Status: met

**HH-R21** WHEN job mode picks the next step THE SYSTEM SHALL take the first open own step (as
LV-R21 defines open and own) whose id is not in the finished set and is not the current step, so a
step the model wrote back as `pending` or `in_progress` after the host finished it is never run
again; WHEN no such step is left it SHALL go back to the main transcript with the step results as
LV-R23 says.
Proves: a-step-the-model-reopens-is-not-run-again
Status: met

**HH-R22** WHEN job mode skips at least one step the model reopened THE SYSTEM SHALL tell the
model once, in the next message the loop builds (appended to the next step's opening, or to the
results message when no step is left),
with the line "Step <ids> already done; not run again." listing the skipped ids in plan order, and
SHALL not repeat that line for the same ids later in the same job.
Proves: a-step-the-model-reopens-is-not-run-again; Unproven (unit test: vam-runtime::job_mode::tests::reopened_steps_get_one_note)
Status: met

**HH-R23** WHEN a job has finished 20 steps and an open own step not in the finished set is still
left THE SYSTEM SHALL end job mode and go back to the main transcript with the results message,
whose last line before "Go on with the task." reads "Job mode ran its 20-step limit; the rest is
for the main thread."
Proves: Unproven (unit test: vam-runtime::job_mode::tests::a_job_stops_after_twenty_steps)
Status: met

**HH-R24** WHEN the loop decides whether to enter job mode or picks a job step THE SYSTEM SHALL keep
LV-R21's meaning of "open" and "own" (pending or in progress, no assignee or `self`); the finished
set only removes steps from that list and never adds one (a regression guard: the two LV3
scenarios stay green unchanged).
Proves: a-long-plan-runs-step-by-step-in-job-mode (existing, must stay green); a-job-step-that-fails-twice-falls-back (existing, must stay green)
Status: met

### Per-thread todo file

**HH-R25** WHEN vamd builds the workspace drive for a session whose run belongs to a thread THE
SYSTEM SHALL write `workspace/.vam/agent/todos.json` in that drive from the board of the run's
(Space, thread), replacing whatever the Space's last commit held there: one item per board step in
`position` order with `id`, `content`, `status` (the board `state`), `assignee`, and `note` when
the step has one. A thread with no board rows gets `[]`.
Proves: each-thread-starts-with-its-own-todo-list
Status: met

**HH-R26** WHEN the session has no run yet THE SYSTEM SHALL leave the file as the commit holds it;
WHEN the board cannot be read THE SYSTEM SHALL still start the session, write `[]` and log one
warning naming the session.
Proves: Unproven (unit tests: vam-orchestrator::task_board::tests::seed_is_empty_list_for_a_thread_without_steps, seed_is_skipped_without_a_run, seed_is_empty_list_when_the_board_cannot_be_read)
Status: met

**HH-R27** WHEN the session's workspace image comes from the golden image cache, or is built and
then kept as a golden image, THE SYSTEM SHALL still give the session its own thread's seed: after
the image is cloned or built, vamd SHALL write the seeded `workspace/.vam/agent/` folder (the
committed folder plus the seed) into the session image, so a cached image never carries another
thread's list into this session (same owner and mode as a built image gives), and the cache key
and hit rate stay as today. On the directory
backend the seed written into the materialized tree is enough.
Proves: each-thread-starts-with-its-own-todo-list; Unproven (unit test, skipped where mke2fs or debugfs is missing: vam-storage::workspace::tests::a_cloned_golden_image_gets_this_sessions_seed)
Status: met

**HH-R28** WHEN vamd writes the seed THE SYSTEM SHALL write only the calling thread's steps, as
data (no field read as an instruction, link or permission), and SHALL not change the board, emit a
plan event, or count as a `todo_write` call.
Proves: each-thread-starts-with-its-own-todo-list; Unproven (unit test: vam-orchestrator::task_board::tests::seeding_leaves_the_board_and_outbox_unchanged)
Status: met

### Records

**HH-R29** WHEN HH2 ships THE SYSTEM SHALL add a row to the spec changes table of
`spec/features/ledger-views/3-job-mode.md` for LV-R21 and LV-R23 (class B, approved by Roshan in the
harness-hardening scope, 2026-12-14) pointing to this spec, and state on `docs/src/content/docs/runtime/agent.md` (job
mode section) that the host keeps a finished set and a 20-step limit, and that the todo file is
seeded from the thread's board at session start.
Proves: Unproven (docs; checked in the spec review)
Status: met

## Scenarios (new)

- `a-step-the-model-reopens-is-not-run-again`: with `harness: { loop: { jobMode: long, jobMinSteps: 2 } }`
  the mock writes a two-step plan; in step 1 it completes step 1; in step 2 it writes the full list
  with step 1 back to `pending` and step 2 `completed` (as real models do). A mock rule answers
  "rerun" to any "Do step 1 only" request whose plan already shows step 2 completed; the results
  message rule answers "All steps done." only when that message holds "Step 1 already done; not run
  again.". Then: the run succeeds, the thread has the note and "All steps done.", and the receipt
  shows `review.jobCalls: 2` (one call per step; a rerun would add calls).
- `each-thread-starts-with-its-own-todo-list`: in one Space, thread A writes a plan with
  `alpha-chore` (its thread and Space ids remembered from `GET /v1/runs?pageSize=1` with
  `identity-request ... remember`); then a `thread: new` run reads `.vam/agent/todos.json`
  (a mock rule after the read answers "leaked" when the result holds `alpha-chore`, else "clean");
  then thread A runs again and reads the file. Then: the new thread's reply is "clean" and thread
  A's second reply is "kept" (mock: read result holds `alpha-chore`).

Both use the mock provider (no model cost), `needs: process`.

## Spec changes

| Date | Requirement | Class | Approved by | PR | Note |
|---|---|---|---|---|---|
| 2026-12-14 | HH-R21, R22, R25 (scenarios) | A | coordinator | HH2 W0 | Scenario wording made exact: the reopen scenario counts 2 job calls (one per step, no write_file step), and thread A's ids are remembered from the runs list. |
| 2026-12-14 | HH-R29 | A | coordinator | HH2 W2 | The seed is described where the todo file is: `docs/src/content/docs/runtime/tools.md` (todo_write and the task board), not in the job mode row of `runtime/agent.md`. |
| 2026-12-14 | HH-R26, R27 | A | coordinator | HH2 W2 | Review details: only `todos.json` is written into a cloned image (the rest of `.vam/agent/` is the committed folder either way); a session with no run gets the committed file written back into a cloned image; a file written into an image is owned by root with the host file's mode (the guest's `todo_write` runs as root, so it can still write it). |
| 2026-12-15 | HH-R25 | A | coordinator (release) | release PR #485 | Found by the release smoke run: `todo-is-recited-each-turn-when-enabled` (TB) read a plan written in another thread, which HH-R25 ends. Its follow-ups now stay in the plan's thread and its mock reads only the last message (`contains`), where only recitation puts the plan; its expectations are unchanged. An empty todo list (`[]`, a thread with no steps) is not recited. |
