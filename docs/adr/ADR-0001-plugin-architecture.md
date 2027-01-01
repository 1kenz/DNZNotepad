# ADR-0001: Build common tools in, keep native plugins out of the product path

- **Date:** 2027-01-01
- **Status:** Accepted, revision 3
- **Deciders:** Owner

## Context

The owner wants Notepad++ plugin functions in a safer editor. Windows plugins cannot run on macOS. Ported
macOS plugins are native code written for Scintilla and AppKit; NotepadRR has neither as its editor core.
One person maintains the project.

## Options

1. **Load plugins into the editor.** Rejected: a plugin gets every right the user has.
2. **Sandboxed helper per plugin as a product feature.** Rejected for now: unproven isolation, high upkeep.
3. **Build the common functions in Rust.** No third-party code at run time, smallest scope. Does not run
   existing plugins.
4. **Base the product on Nextpad++ instead.** Best plugin coverage, but GPL-3.0 and in-process plugins.

## Decision

Option 3. The application loads no plugins. Option 2 is not planned.

If plugins are ever reconsidered, these rules apply:
- The helper holds a real Scintilla mirror. `SCI_*` calls and cached `NPPM_*` state are answered locally and
  synchronously. Nothing in the editor waits for the helper.
- A command works on a snapshot of document version N and returns one edit package. The editor applies it as
  one undo step if the version is still N, otherwise rejects it. No merging.
- The editor alone owns undo, saving and permissions.
- Raw `wParam` and `lParam` values never cross the process boundary. Each message has a typed schema and a
  permission class.
- Library validation is disabled only in the helper.

## Verified platform facts (2027-01-01)

| Topic | Finding | Source |
|---|---|---|
| Child processes | App Sandbox does not forbid them. A child inherits the sandbox. A program started through NSWorkspace is not a child. | Apple DTS, forums thread 706390 |
| Third-party libraries | The Disable Library Validation entitlement exists for plugins of other teams, and makes it harder to pass Gatekeeper. | Apple documentation; forums threads 706437, 706414 |
| XPC services | No API to create several instances of the same service. A developer test saw the same Application Support location in every instance. | Forums thread 859265 |
| Stricter helper type | Enhanced Security helper extensions have a tighter sandbox. DTS says they need macOS 26. Whether they can load third-party libraries is unknown. | Apple documentation; forums thread 859265 |

Forum findings came from search extracts; read the full threads before the research track starts.

## Licensing

Do not copy the GPL-3.0 Nextpad++ header or host. Questions for a lawyer before any plugin feature ships:
combined work over close IPC, a catalog that downloads GPL binaries, and use of the Notepad++ name.

## Consequences

- Positive: the product does not depend on unproven isolation.
- Negative: existing plugins do not run in Phases 1 to 3.
- Cost of reversal: low. Plugins can be reconsidered later without changing the editor.

## Decision Registry Summary

| Field | Value |
|---|---|
| ID | ADR-0001 |
| Status | Accepted |
| Category | Security / Architecture |
| Impact | High |
| Summary | Common text tools are built in Rust. The application loads no plugins. |
