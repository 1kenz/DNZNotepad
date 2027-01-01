# SPEC-0004: Markdown preview

- **Status:** Requested by the owner on 2027-01-01. Built, tested on Linux.

## Goal

Read a Markdown file as a finished page, beside its source or alone.

## Behavior

- **View → Markdown Preview** (⇧⌘V) or the book button opens a page beside the source. It follows the text while typing.
- Headings, links, quotes, inline code and file paths have their own colors, all with a contrast of at least 4.5:1.
  The text follows the font size of the editor, and the line between source and page can be dragged.
- **Reading View** hides the source.
- Other file types show a short notice. The limit is 1 MiB.

## Security rules

- Addresses in a document are never loaded from the network. Remote, `data:` and `file:` images show their text.
- Local images must be PNG, JPEG, GIF or WebP of at most 16 MiB, named by a relative path. After symbolic links are
  resolved they must lie in the document's repository, or in its folder outside of one.
- `http`, `https` and `mailto` links open in the browser after a click. Relative links to Markdown files in the same
  project open in the editor. Every other link is refused, and no program is started.

## Acceptance criteria

1. A document with remote images causes no network request.
2. Tests cover paths outside the project, symbolic links, schemes and file types.
3. All texts exist in the 11 language files.
