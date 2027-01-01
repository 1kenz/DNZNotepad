# ADR-0002: Own update module without an installer

- **Date:** 2027-01-01
- **Status:** Accepted
- **Deciders:** Owner (behavior), based on SPEC-0002

## Context

Updates must never install without a click, and automatic download must be possible.

## Options

1. **Sparkle 2.** Common and mature, but installs automatically downloaded updates on quit.
2. **Own module that replaces the application.** Full control, but own installer code is risky.
3. **Own module that verifies and opens the disk image.** One manual step more, no installer code.

## Decision

Option 3. Signatures use Ed25519 from `ring`, which was already in the lock file. Transport uses the system's
`curl`, with redirects checked against a host list. Downloads get the quarantine mark, so Gatekeeper checks them.

## Consequences

- Positive: the rule "nothing without a click" holds by design.
- Negative: the user drags the application and has to quit it first. The macOS proxy settings are not read; a
  proxy is set in Preferences.
- Cost of reversal: low.

## Decision Registry Summary

| Field | Value |
|---|---|
| ID | ADR-0002 |
| Status | Accepted |
| Category | Security |
| Impact | High |
| Summary | Updates are checked, downloaded and verified by an own module. The user installs them from the disk image. |
