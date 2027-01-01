# ADR-0003: Publish the source code

- **Status:** Accepted by the owner on 2027-01-01
- **Date:** 2027-01-01

## Context

DNZ keeps source repositories private by default. DNZ Notepad promises no telemetry and no plugins, and nearly all of
its code is the MIT-licensed NotepadRR.

## Decision

The source is public under the MIT license. The `main` branch starts with the unchanged NotepadRR snapshot, so the
first pull request shows exactly what DNZ added. The first screen of the README and the website names NotepadRR.

## Consequences

- Everyone can check the promises, and may copy or sell the code.
- Signing keys stay outside the repository. The invisible watermark layer is not used here.
- Released applications contain the license texts of all packages.
