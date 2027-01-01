# SPEC-0001: One secure editor with built-in tools

- **Status:** Approved by the owner on 2027-01-01, revision 3.
- **Date:** 2027-01-01
- **Related:** [ADR-0001](../adr/ADR-0001-plugin-architecture.md) · [Threat model](../threat-models/plugin-host.md)

## What changed in revision 3

The owner chose one application without plugins: the most used plugin functions are built in. The native
plugin research track is removed. Phases 1 and 2 are implemented, see the status section.

## What changed in revision 2

Two external reviews agreed that 182 native plugins must not be the product goal, and that common functions
should be built in. Revision 1 also claimed that process launching "stays blocked". App Sandbox does not
provide that, so the claim is withdrawn.

## Goal

DNZ Notepad is a macOS editor based on NotepadRR 1.0.3 with safer defaults and the most useful text tools
built in. It loads no plugins.

## Evidence

Static analysis of the Nextpad++ registry on 2027-01-01, nothing executed: 182 plugins, 181 analyzed,
174 use AppKit UI, 36 import networking, 36 import process launching, 41 carry no Developer ID certificate,
838 distinct `SCI_*` and 145 `NPPM_*` messages. These are estimates from imports and source text.

Already in NotepadRR 1.0.3, so not to be rebuilt: text comparison, line sorting and duplicate removal,
whitespace and case tools, checksums, binary and hex clipboard conversion, regex search, macros.

## Status (2027-01-01)

| Item | State |
|---|---|
| Name, bundle ID, profile folder, icon | Done |
| Update check off, backup on by default | Done |
| `zbus`, `zvariant`, `zgvariant` updates, CI, `SECURITY.md` | Done. CI has not run yet |
| JSON, XML, Base64 and URL tools | Done |
| About screen v1.1 | Open, still the system panel |
| First-launch notice about unencrypted recovery | Open |
| Build and test on a Mac | Open |
| Hex view, CSV table, spell check, Markdown preview, HTML export | Phase 3, needs design variants |

## Choice of functions

Download counts could not be read. The choice follows plugins that Notepad++ users and guides name
repeatedly: Compare (already present), XML Tools, JSON Viewer and JSTool, MIME Tools, HEX-Editor,
DSpellCheck and NppExport. NppExec and PythonScript run programs and NppFTP stores credentials, so they
stay out.

## Product track

### Phase 1: Identity and hardening
- Name `DNZ Notepad`, bundle ID `com.dnz.notepad`, own profile folder and icon, About screen v1.1.
- Update check off until a DNZ release feed exists. Never points to upstream.
- `Simple backup` on by default.
- Local recovery stays on so that a crash loses no text, and the first launch says that it is stored
  unencrypted and offers to turn it off. Encryption is crypto code and needs its own spec.
- Update `zbus` to 5.19.3 / 6.12.0 or later, `zvariant` to 5.15.2 or later, `zgvariant` to 2.1.0 or later.
- CI with pinned actions: tests, Clippy, `cargo audit`, gitleaks, SBOM. Add `SECURITY.md`.

### Phase 2: Built-in text tools
Menu commands on the selection or the whole document. Each is one undo step, works offline and leaves the
text unchanged on error.
- JSON: validate, format, minify. Must keep key order, duplicate keys and number text exactly.
- XML: validate and indent. No DTD or external entity processing. Mixed content is left as is.
- Base64 and URL encode and decode. JSON string escape and unescape.

### Phase 3: Views that need UI design
Hex view, CSV table, JSON tree, spell check, Markdown preview and HTML export, each after the DNZ design pipeline (three variants, then freeze). The hex view needs
a byte model, because the UTF-8 rope cannot hold arbitrary bytes.

## Acceptance criteria for Phases 1 and 2
1. All upstream core tests pass. Baseline: 160 passed, 3 ignored.
2. No build contacts an upstream address.
3. Each tool has tests for valid, invalid, empty, large and non-ASCII input.
4. Formatting then minifying JSON changes only insignificant whitespace.
5. `cargo audit` reports no open vulnerability. Exceptions are recorded in `docs/exceptions/`.
6. `dnz_check` has no blocker.

## Build constraint
The core crate is tested on Linux. The macOS app can only be built and tested on the owner's Mac, with full
Xcode and Rust 1.95 or later.
