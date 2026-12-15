# Harness hardening, Part 2: honest node (design)

Status: APPROVED 14 Dec 2026 (coordinator for Roshan, under his overnight go; all recommended answers). Lane `harness-hardening`, branch `fix/harness-hardening`. Read against VAM `main` at `540216c`. Comes after rc.8.

## 1. What it solves

The rc.7 tests could not tell "broken" from "not set up". A node with no document reader, no vision model or no advisor model fails quietly, and the agent gets a fallback that looks like success. Part 2 adds `vam node check`, which lists each feature as working or off and why, and has tools tell the agent the real reason. Scope: [Harness hardening scope](https://claude.ai/artifact/PZcaSRXidVW2svVd5Zq9RE), Part 2.

## 2. How it works

```mermaid
flowchart TD
  A["Admin runs: vam node check"] --> L["Local checks on the node host"]
  A --> R["Reads existing routes: GET /v1/node, /v1/node/allowed-models, /v1/hosted/brokers"]
  L --> L1["/dev/kvm, guest kernel, Landlock, suspend switch"]
  L --> L2["Base manifest: reader, renderer, PDFium present"]
  R --> R1["Model roles: main, advisor, helper, vision, judge, embedding"]
  R --> R2["Brokers registered and answering: web, schedule, notify, memory"]
  L1 --> OUT["One line per feature: working, off (reason), fix"]
  L2 --> OUT
  R1 --> OUT
  R2 --> OUT
  OUT --> EXIT{"Anything a default run needs is off?"}
  EXIT -->|"yes"| E1["exit 1"]
  EXIT -->|"no"| E0["exit 0"]
  T["Agent calls a tool that can't work on this node"] --> TR["Tool answer: the plain reason plus 'an admin can run vam node check'"]
```

```mermaid
sequenceDiagram
  participant Admin
  participant CLI as vam node check
  participant FS as Node host files
  participant V as vamd
  Admin->>CLI: vam node check
  CLI->>FS: read base manifest, /dev/kvm, kernel facts
  CLI->>V: GET /v1/node, /v1/node/allowed-models, /v1/hosted/brokers
  V-->>CLI: existing answers
  CLI-->>Admin: table of features, exit 0 or 1
```

The logic:

1. `vam node check` runs on the node host, like `vam node init --check`. It reads local files and existing routes only.
2. Each feature is one row: name, `working` or `off`, the reason, and the fix (a command or a setting).
3. "Off" is split into **needed** (a default run uses it: document reader, main model) and **optional** (advisor, helper, vision, suspend, memory broker). Exit 1 only when a needed feature is off.
4. In the guest, `read_file` with no reader, `view_page` with no renderer, and an image read with no vision model each answer with the real reason, not a quiet fallback.
5. A first look at why triage never picks `unblock`: a written finding in the design folder, not code.

## 3. Data

| Item | Type | Who writes it | Change |
|---|---|---|---|
| Base manifest (`<image>.base.json`) | JSON | `build-rootfs.sh` | Adds `tools`: `{"vamDoc": "<version>", "vamDocRender": "<version>", "pdfium": "<pin>"}`, empty when absent. |
| Feature list | in the CLI only | `vam node check` | New. Not stored. |

No new table, route or proto field.

## 4. Interfaces

| Interface | Change |
|---|---|
| `vam node check [--json]` | New CLI subcommand. Text: one line per feature. JSON: `{"features":[{"name","state":"working"/"off","needed":bool,"reason","fix"}]}`. Exit 1 when a needed feature is off. Needs the admin key for the route reads; with no key it shows the local rows and marks the rest "not checked". |
| `read_file` on a document with no `vam-doc` | Answer keeps the binary line and adds: "The document reader is not installed on this node. An admin can run `vam node check`." |
| `view_page` with no renderer | `render_failed` answer names the missing renderer the same way. |
| Image read with no vision model | Says no vision model is enabled on this node, instead of the size line alone. |

No new built-in tool.

## 5. Permissions and safety

- The CLI reads only. It changes nothing on the node.
- The route reads use the caller's key and its existing scopes (`node:read`). Nothing new is exposed.
- Fix lines name commands and setting names only, never secrets or keys.
- Tool reasons say what is missing, not where or how the node is set up.

## 6. Failure paths

| Case | What happens |
|---|---|
| vamd not running | Local rows print; route rows say "vamd is not answering" with the start command. |
| Old base manifest with no `tools` | Reader rows say "unknown: rebuild the base with vam node init". |
| Key lacks `node:read` | Route rows say "not checked: needs an admin key". |
| A broker hangs | Each probe has a 3-second timeout; the row says "not answering". |

## 7. What it changes in existing designs

| Existing piece | Effect |
|---|---|
| `vam node` CLI | **Extends**: one new subcommand, beside `status` and `init --check`. |
| Base manifest | **Extends**: one more field, written by the build. |
| Read anything RA-R15 (no reader means the binary line) | **Deviates**: the binary line gains a reason sentence. **Your choice** (small text change to an approved requirement). |
| `view_page` RA-R34 `render_failed` | **Extends**: same code, clearer text. |
| Node status route | **Used as is**. The scope chose CLI first; no field is added. |

## 8. Phases

| Phase | Outcome | Size | Depends on |
|---|---|---|---|
| HH5 Node check | `vam node check` lists every feature, working or off, with a fix | M | HH1 (manifest `tools` field) |
| HH6 Honest tool answers | Agents get the real reason when a tool can't work here; triage finding written | S | HH5 |

## 9. Questions

1. **Change RA-R15's text so the binary line also gives the reason?** Recommended: yes. **Your choice** (approved requirement text).
2. **Exit 1 only for needed features, not optional ones?** Recommended: yes, so scripts can use it as a gate.
3. **Keep the check CLI only for now (no route field)?** Recommended: yes, as the scope said; a route field can follow once the app needs it.

## 10. Please confirm

Approved. Next: /spec for phases HH5 and HH6.
