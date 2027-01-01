# Security Policy

## Reporting a vulnerability

- **Serious, or not sure:** [report it privately on GitHub](https://github.com/1kenz/dnz-notepad/security/advisories/new). Only the maintainers can see it.
- **Minor, or you have a fix that is safe to show:** [open a pull request](https://github.com/1kenz/dnz-notepad/pulls). Pull requests are public.

Include a description, steps to reproduce and the affected version. Leave out passwords, keys and personal data.
We acknowledge reports within 3 business days.

## Design

- No plugins are loaded. Every tool is part of the application and works offline.
- No telemetry. The update check runs only after the user agreed, and sends no identifier. GitHub sees the IP address.
- Updates are Ed25519-signed and never installed without a click.
- The HTML preview blocks the network, keeps JavaScript off until you allow it and refuses hidden files and files outside of the project.
- The Markdown preview loads nothing from the network and shows only images of the same project.
- XML with a DTD is refused, so external entities and entity expansion are impossible.
- Format tools limit input to 64 MiB and nesting to 256 levels.
- Unsaved text is kept for recovery as **plain text**, readable only by the user account. Turn it off
  with **File → Toggle Local Recovery** before working with secrets.
- Saving keeps one backup of the previous version, also as plain text.
