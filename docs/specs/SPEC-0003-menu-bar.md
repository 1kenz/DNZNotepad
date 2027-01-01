# SPEC-0003: Shortcuts in the macOS menu bar

- **Status:** Approved by the owner on 2027-01-01, variant B. Written, not built on a Mac yet.
- **Date:** 2027-01-01

## Goal

DNZ Notepad gets an icon in the macOS menu bar with quick commands, as ZoomDNZ, DNZ Lingua, DNZ-Scenes,
DNZDeck and dnz-assistant already have. Notion offers the same idea: search from the menu bar, a shortcut
the user can change and a setting that hides the icon.

## Variants

| Variant | Content |
|---|---|
| A. Minimal | New document, Open…, Show DNZ Notepad, Quit |
| B. Quick tasks (suggested) | A, plus New from clipboard, Recent files (5), Format JSON in clipboard, Check for updates, Settings |
| C. Quick panel | A small window under the icon with a note field and search |

## Rules

- **Preferences → General → Show in menu bar**, on by default. Hiding it changes nothing else.
- The icon is a template image, so it follows light and dark mode.
- Shortcuts appear next to the commands. The global shortcut (**⌃⌥N**, new document) is still open.
- The clipboard is read only when the user picks a clipboard command.
- Recent files follow the existing setting. With zero entries the submenu is hidden.
- No launch at login by default.

## Acceptance criteria

1. Every command works with several windows. The application quits with its last window, and the icon with it.
2. VoiceOver reads the icon and each command.
3. All texts exist in the 11 language files.
4. Quit keeps the existing question about unsaved changes.

The code is Objective-C and can only be built and tested on a Mac.
