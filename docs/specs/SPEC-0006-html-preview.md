# SPEC-0006: HTML preview

- **Status:** Requested by the owner on 2027-01-01. Written, checked on a Mac by `scripts/test-html-preview.sh`.

## Goal

Show an HTML file with its CSS and JavaScript as a finished page while writing it.

## Behavior

- A right click on a tab offers **Markdown Preview** or **HTML Preview**, depending on the file. ⇧⌘V and the book button
  do the same for the active tab.
- The page opens in a window of its own, drawn by WebKit. Menus and dialogs of the editor stay usable, and the window
  can be as narrow as a phone. Buttons set phone, tablet and full width.
- It follows unsaved text of every open HTML, CSS, JavaScript and SVG file of the project after a short pause.
- macOS only. Linux has **View → Launch in Browser**.

## Security rules

| Topic | Rule |
|---|---|
| JavaScript | Off. **Run JavaScript** turns it on for the document until another one is previewed |
| Network | Blocked by a content rule list and a content security policy. Without the rule list nothing is loaded |
| Files | Only web file types of the document's repository, or its folder outside of one. Hidden files and symbolic links that lead out are refused |
| Links | Web links open in the browser while JavaScript is off. With JavaScript on they are refused, because a script could put file contents into the address |
| Traces | Cookies and storage exist only while the window is open. Camera and microphone are refused |

Pages run in WebKit's own sandboxed process, not in the editor. WebKit is loaded with the first preview.

## Limits

Fonts, styles and scripts from a CDN do not load. Files are limited to 32 MiB each, open texts to 1 MiB each.
