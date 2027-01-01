# SPEC-0002: Shared update module for DNZ applications

- **Status:** Approved by the owner on 2027-01-01. Revision 2: gate U1 failed, so own module instead of Sparkle.
- **Date:** 2027-01-01
- **Target after approval:** standard and templates in DNZ-Core through a pull request, first use in DNZ Notepad.

## Required behavior

1. The application checks GitHub for a new version, at most once a day and on a manual command.
2. It never installs on its own. Installation starts only when the user clicks **Install**.
3. Settings let the user choose:

| Setting | Default |
|---|---|
| Check automatically | On, explained on first launch |
| Download automatically | Off |
| Include beta versions | Off |

4. States: idle, checking, up to date, available, downloading, ready to install, failed. Each has a text, an
   action and a screen reader label. **Skip this version** and **Later** are always available.

## Design

**Gate U1 failed.** Sparkle 2.11.2 installs an automatically downloaded update when the application quits, even
if the delegate takes over (`SPUUpdaterDelegate.h`). Its extraction step starts the installer, and there is no
hook between download and extraction. Required behavior 2 and the optional automatic download cannot both be
met with it.

The DNZ module therefore checks, downloads and verifies, and **Install…** only opens the disk image. The user
drags the application to Applications. It contains no installer code. See ADR-0002 and
`DNZ-Core/core/standards/update-standard.md`, which is the valid contract.

| Part | State |
|---|---|
| Verification, download, states, settings, 11 languages in DNZ Notepad | Done, tested on Linux |
| Standard, skill, signing tool, templates, `dnz_check` rule in DNZ-Core | Written, waiting for the owner's pull request |
| Swift verification core | Written, not compiled yet |
| Public release repository, signing key | Owner |
| Update from one version to the next on a Mac | Open |

## Distribution

- Repositories are private by default. The GitHub releases endpoint needs no login only for public
  resources, and a token inside an application is a leaked secret. Binaries and feeds therefore go to one
  **public release repository** without source code.
- The feed is a static file, so users behind one address do not share the limit of 60 unauthenticated API
  requests per hour.
- Each release has notes, a SHA-256 value, a signature and an SBOM. Published versions are never replaced.

## Security (STRIDE)

| # | Threat | Risk | Mitigation |
|---|---|---|---|
| U-1 | Stolen GitHub account publishes malware | HIGH | Updates need an EdDSA signature. The private key never reaches GitHub, CI or an AI context |
| U-2 | Feed or download is changed in transit | HIGH | HTTPS only, host allowlist, signature and size checked before the file is opened |
| U-3 | Old vulnerable version is offered | HIGH | Only higher versions are accepted, no downgrade path |
| U-4 | Signing key is lost or stolen | HIGH | Keychain plus an offline backup, written rotation runbook |
| U-5 | Check reveals user data | MEDIUM | No identifier and no system profile. The request shows GitHub the IP address, which the privacy notice states |
| U-6 | Failed check blocks the application | LOW | Background request, timeout, silent unless started by hand |

Every check fails closed: an update that cannot be verified is deleted and never offered.

## DNZ-Core changes (one pull request, nothing applied without approval)

- `core/standards/update-standard.md`: the behavior, settings, states and security rules above
- `core/templates/update/`: wrapper, settings texts in English, Turkish and German, feed example
- `core/skills/app-update/SKILL.md`: how to add the module to a project
- `core/ci-templates/github-release.yml`: pinned actions, SBOM and checksum
- `dnz_check`: a rule for desktop applications without the module

## Acceptance criteria

1. Tests cover each state, a wrong signature, a wrong size, a downgrade, an unknown host, a timeout and no network.
2. No setting combination installs without a click.
3. A change to one byte of the update file is refused.
4. DNZ Notepad updates from a test version to the next on a Mac.
5. No check goes to the upstream project.

## Needed from the owner

- Name of the public release repository. Suggested: `dnz-releases`.
- Whether an Apple Developer ID is available. Without it macOS warns about downloaded updates.
- Creating the signing key on the Mac.
