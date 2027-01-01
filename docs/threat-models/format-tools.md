# Threat Model: Format tools

- **Date:** 2027-01-01 · Input is untrusted text from any file or the clipboard.

| # | STRIDE | Threat | Risk | Mitigation | Status |
|---|---|---|---|---|---|
| F1 | I | XML external entity reads a local file | HIGH | Every DTD is refused, tested | Closed |
| F2 | D | Entity expansion or deep nesting fills memory | HIGH | No DTD, 256 levels, 64 MiB input, tested | Closed |
| F3 | T | Formatting changes data silently | HIGH | JSON tokens are copied as written, XML text is kept, tested | Closed |
| F4 | T | Decoding puts binary data into a document | MEDIUM | Only UTF-8 without NUL is accepted, tested | Closed |
| F5 | T | Result lands in text that changed meanwhile | MEDIUM | Revision and selection are checked before the edit | Closed |
