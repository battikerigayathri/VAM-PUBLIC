---
feature: tool-call binding
code: TC
lane: tool-call-binding (one fix PR to main)
phase: TC3
title: Gap notes print as plain text
status: approved
approved_by: Roshan, 2026-12-14 (chose to finish the harness review fixes)
design: harness review, 2026-12-10
new_routes: []
changed_routes: []
locked_decisions_relied_on:
  - Gap notes GN-R15: subjects are shown as text.
---

# TC3: Gap notes print as plain text

## Intent

The `vam node gap-notes` report prints every field it receives as plain text, as it already does
for an agent's own words (GN-R51).

## Out of scope

- The report's route and its fields (unchanged).
- Requiring Landlock for a `run` command: the pinned guest kernel is built without it, so that
  needs a kernel change first and is the owner's choice.
- A cap on open streams per node: it changes what `GET /v1/stream` answers, so it is the owner's
  choice.

## Requirements

**TC-R8** WHEN `vam node gap-notes` prints a row THE SYSTEM SHALL drop control characters from
the kind, reason, subject and dates it prints.
Proves: Unproven (unit test: vam-cli::cmd::node::tests::host_rows_print_as_plain_text)
Status: met
