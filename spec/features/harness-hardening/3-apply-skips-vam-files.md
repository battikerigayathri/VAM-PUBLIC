---
feature: Harness hardening, Part 1
code: HH
lane: harness-hardening (branch fix/harness-hardening)
phase: HH3
title: Apply skips VAM's own files
status: shipped (2026-12-15, release harness-hardening HH1-HH4, v0.1.0-rc.8)
verified: 2026-12-14, W0 #478 and W1 #480 merged into fix/harness-hardening; CI green (smoke needed its one re-run: asking-a-background-job-for-changes-continues-on-the-latest-files then.1 reads report.txt before the async Apply queue pass, a pre-existing race unrelated to HH3); spec review: HH-R30..R34 met
approved_by: coordinator for Roshan (owner), 2026-12-14 19:22Z, under Roshan's 2026-12-14 overnight go (recommended answers: skip only skills/mcp-*/; scenario stays an end-to-end guard if the process lane cannot reproduce the rewrite)
requirement_ids: HH-R30 to HH-R39 (HH1 uses R10s, HH2 R20s, HH4 R40s)
design: design/harness-hardening.md (§2 HH3 flow, §7 row "Background compare", §8 row HH3)
scope: https://claude.ai/artifact/PZcaSRXidVW2svVd5Zq9RE (Part 1)
tracker: .cursor/workstreams/harness-hardening.md (made at /build)
new_routes: []
changed_routes: []
locked_decisions_relied_on:
  - BG-R19, BG-R23, BG-R42, BG-R43 (spec/features/background-agents/1 and 2): review and Apply are a host three-way compare by chunk list over the user's paths; `.vam/` and `workspace/.vam/` are the host's own and never compared.
  - vamd writes each MCP connection's skill at every session start (`mcp_registry.rs:2145` `seed_mcp_skills`, called from `manager.rs:2418-2441`) into the session's `materialized/skills`, which is the Space's `skills/` folder, as `skills/mcp-<connection>/manifest.json` and `SKILLS.md`. Both carry a per-session fence key (`mcp_registry.rs:1806`), so their bytes differ between any two sessions.
  - No new route, field, table, event, receipt line or app screen (design §4).
---

# HH3: Apply skips VAM's own files

Notes: code lines are VAM `fix/harness-hardening` at `ffcdfa2`.

## Intent

A background job is reviewed and applied by comparing three file lists. The MCP skill folders
that vamd rewrites at every session start differ between the job's copy and the main Space even
when nobody touched them, so the review lists them and Apply can show false conflicts. HH3 treats
`skills/mcp-<id>/` like `.vam/`: VAM's own files, skipped by the compare, Apply, the review card
and Ask for changes.

## Out of scope

- Any change to how or where MCP skills are seeded, or to the fence key.
- Other folders under `skills/` (catalog skills, `hosted-*`, the pages skill). They carry no
  per-session bytes today and stay compared as user files.
- Any change to the review card's shape, the Apply route, events or the receipt.
- Undo apply, and any Squrell App change.

## The rule

A path is an MCP skill path when its first part is `skills`, its second part is `mcp-` followed
by at least one character, and it has a third part. Example: `skills/mcp-jira/manifest.json`.
One helper in `three_way.rs` (today `outside_vam`) decides "VAM's own path" for all four
functions, so the compare, Apply and the rebuild never disagree.

## Requirements

**HH-R30** WHEN the three-way compare (`vam_storage::three_way`, used by the review in BG-R19 and
again by Apply) meets an MCP skill path THE SYSTEM SHALL leave it out of both the changed files
and the conflicts, exactly as it does for `.vam/` and `workspace/.vam/`.
Proves: unit test `three_way_skips_mcp_skill_folders` (new, `vam-storage`): base, copy and main
each hold `skills/mcp-jira/manifest.json` and `skills/mcp-jira/SKILLS.md` with three different
chunk lists, and the copy also changed one user file; the result lists only the user file and no
conflict.
Status: met

**HH-R31** WHEN a job comes back for review (BG-R19, BG-R20) THE SYSTEM SHALL store and show no MCP
skill path in the job's `changed_files` or `conflicts`, because both come from the compare in
HH-R30.
Proves: `a-background-job-applies-cleanly-beside-a-connection` (new): the member has an MCP
connection, so every session seeds its skill; the job writes one file; the review gate's message
names that file and no `mcp-` path; Apply succeeds with the file in the main Space and the job
applied. This scenario is the end-to-end guard; HH-R30's unit test is the proof of the skip.
Status: met

**HH-R32** WHEN Apply is given a change that names an MCP skill path
(`vam_storage::apply_changes`) THE SYSTEM SHALL refuse it as `UnsafePath`, as it does for `.vam/`,
so main's own MCP skill entries are never replaced by the copy's.
Proves: unit test `apply_changes_refuses_mcp_skill_path` (new, `vam-storage`).
Status: met

**HH-R33** WHEN Ask for changes rebuilds the job's copy (`vam_storage::rebuild_copy`, BG-R42,
BG-R43) THE SYSTEM SHALL take the copy's own MCP skill entries from the copy, as it does the
copy's `.vam/` and `workspace/.vam/`, and never count them as kept changes or overlaps. (The next
session of the copy reseeds them anyway.)
Proves: unit test `rebuild_copy_keeps_its_own_mcp_skills` (new, `vam-storage`): differing
`skills/mcp-x/` on all three sides; the result holds the copy's entries, `kept` counts only user
files, `overlaps` is empty.
Status: met

**HH-R34** WHEN a path only looks like an MCP skill path (`skills/mcp-x`, a file with no third
part; `skills/mcp-notes.md`; `skills/mcpx/a`; `skills/mcp-/a`, an empty id;
`workspace/skills/mcp-x/a`; `docs/skills/mcp-x/a`) THE SYSTEM SHALL compare it as a user file, as
today.
Proves: unit test `mcp_look_alike_paths_are_user_files` (new, `vam-storage`): each path changed by
the copy only is listed as a change; changed differently on both sides, as a conflict.
Status: met

## Notes for the build

- Wording "outside `.vam/` and `workspace/.vam/`" gains "and `skills/mcp-*/`" in: `three_way.rs`
  doc comments (lines 5, 62-64, 129-130, 159-161, 217-218, 236, 275), BG-R19 and BG-R23
  (`background-agents/1-start-review-apply.md`), BG-R42 (`background-agents/2-ask-for-changes.md`)
  and `docs/src/content/docs/runtime/workflow.md` lines 83-85. The background-agents specs get a
  Spec changes row for BG-R19, BG-R23 and BG-R42 pointing here (class A: the approved design
  extends them).
- Scenario ids never name requirement ids.

## Spec changes

| Date | Requirement | Class | Approved by | PR | Note |
|---|---|---|---|---|---|
