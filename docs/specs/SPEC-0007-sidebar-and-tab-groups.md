# SPEC-0007: Folder sidebar and tab groups

- **Status:** Requested by the owner on 2027-01-01. Built, tested on Linux.

## Folder sidebar

- One click opens a file or expands a folder.
- ⌘B, the first toolbar button and **View → Folder as Workspace** show or hide the sidebar.
- The right edge can be dragged. The width is not saved: every window starts with 242 points.

## Tab groups

- **Tab Group** in the menu of a tab creates a group, joins an existing one or leaves it. Dragging a tab does the same.
- A group has a name and one of five colors. A click on the name folds it, and the current tab stays visible.
- Members stand side by side. Pinned tabs cannot join.
- Every saved tab carries a copy of its group, so older sessions load unchanged. Names are limited to 120 bytes.
- **Close Group** asks about unsaved changes as closing a tab does.
- The middle mouse button closes a tab, except a pinned one.

## Release

Releases are for Macs with Apple silicon. `scripts/package-gpui.sh` refuses other processors.
