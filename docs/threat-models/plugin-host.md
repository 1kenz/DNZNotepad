# Threat Model: Plugin host

- **Date:** 2027-01-01 · **Status:** Not active. ADR-0001 rules out plugins; kept in case that decision is reopened

```
[registry + zip] --HTTPS--> [plugin manager] --> [plugin store]
                                 | boundary 1          |
[editor, all user rights] <== IPC, boundary 2 ==> [helper: sandbox + Scintilla + plugin]
                                                       | boundary 3
                                                 [files, network, processes]
```

Sensitive data: the full text of open documents, including unsaved text, and file paths.

| # | STRIDE | Threat | Likelihood | Impact | Risk | Mitigation | Status |
|---|---|---|---|---|---|---|---|
| T1 | E | Plugin reads user files or starts programs | M | H | HIGH | App Sandbox helper without user-folder access. Process launching is NOT blocked by App Sandbox, see T8 | Open |
| T2 | T/S | Registry or release asset is replaced | M | H | HIGH | Registry pinned by commit, SHA-256 checked at install and before each load | Open |
| T3 | T/E | Helper sends malformed IPC to the editor | M | H | HIGH | Typed messages, size limits, bounds checks, fuzz tests, no pointers over IPC | Open |
| T4 | T | Late or conflicting edits corrupt a document | M | H | HIGH | Versioned edits, stale versions rejected, one undo step per command | Open |
| T5 | I | Plugin sends document text out | M | H | HIGH | No network by default, permission per plugin, active-plugin indicator | Open |
| T6 | D | Plugin hangs or crashes | H | L | MEDIUM | Timeout, kill and restart helper, editor never waits on the main thread | Open |
| T7 | I | Recovery files keep secrets in plain text | M | M | MEDIUM | Explicit choice on first launch, files owner-only | Open |
| T8 | E | Plugin starts an app through Launch Services that does not inherit the sandbox | M | H | HIGH | Gate R2, no promise to users until proven | Open |
| T9 | E | Plugin makes the editor open files or other tabs for it (confused deputy) | M | H | HIGH | Permission class per message, check plugin, document and version on each request | Open |
| T10 | I | Plugins share one container, so a network plugin reads data another plugin left | M | H | HIGH | Separate bundle ID per helper slot, gate R3 | Open |
| T11 | T | File or a dependent library changes between check and load | L | H | MEDIUM | Plugin folder not writable by helpers, verify dependent libraries too | Open |
| T12 | I | Plugin reads the clipboard | M | M | MEDIUM | Show the risk before install | Open |

Residual risk: a plugin that gets network permission can send any text it can see. The permission prompt
must say so.
