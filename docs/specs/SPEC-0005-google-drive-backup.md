# SPEC-0005: Backup with a Google account

- **Status:** Deferred by the owner on 2027-01-01. Nothing is built.

## Available today

**Preferences → Backup** already accepts another folder. With Google Drive for desktop, choose a folder in Google
Drive: every save then puts the previous version there, without a login in DNZ Notepad.

## Proposal: direct connection

- Off by default. **Preferences → Backup → Connect Google Account…** opens the login in the browser (OAuth 2.0 with PKCE
  and a loopback address). The application never sees the password.
- Only the scope `drive.file`: the application can reach files it created itself, nothing else in the Drive.
- The refresh token stays in the macOS Keychain. **Disconnect** revokes and deletes it.
- Uploaded: backup copies and, if chosen, settings. Recovery text of unsaved documents is never uploaded.
- Copies are encrypted on the Mac before the upload with a passphrase of the user. Without the passphrase they cannot
  be restored, also not by DNZ.

## Needs before building

1. Owner: a Google Cloud project with an OAuth consent screen, and a published privacy policy.
2. Threat model, GDPR and KVKK check, and an ADR.
3. New wording for "works offline" in the README and on the website.

## Open question

Is the folder of Google Drive for desktop enough, or is the direct connection needed?
