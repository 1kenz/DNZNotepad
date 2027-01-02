<p align="center"><img src="docs/images/banner.jpg" alt="DNZ Notepad, a calm text editor for the Mac. A chameleon sleeps on a green stem."></p>

<p align="center">
  <a href="https://github.com/1kenz/dnz-releases/releases/tag/dnz-notepad-v0.1.0"><b>Download</b></a> ·
  <a href="https://1kenz.github.io/DNZNotepad/">Website</a> ·
  <a href="docs/guide.md">Guide</a> ·
  <a href="SECURITY.md">Security</a> ·
  <a href="CHANGELOG.md">Changelog</a>
</p>

DNZ Notepad is a text editor for macOS with tabs, macros and the familiar Notepad++ menus. JSON, XML, Markdown
and HTML tools are built in, so there are no plugins to install or trust.

![Two files side by side in DNZ Notepad](docs/images/split.png)

## A tour

### One line in, a readable file out

Format, minify and validate JSON and XML. Key order, duplicate keys and numbers stay as you wrote them.

![A JSON file on one line becomes an indented file](docs/images/format-json.gif)

### Read Markdown beside its source

Press **⇧⌘V**. The page follows your typing, and headings, links, quotes, code and file paths have their own colors.
**Reading View** hides the source when you only want to read.

![Markdown source on the left and the finished page on the right](docs/images/markdown.png)

### Keep a project together

**⌘B** shows your folders, and one click opens a file. Give related tabs a group with a name and a color.

![Folder sidebar on the left, two tabs in a purple group called Notes](docs/images/workspace.png)

### See what changed, down to the word

![Two versions of a YAML file compared side by side](docs/images/compare.png)

### Light, dark or like your Mac

![The same two files in the dark theme](docs/images/dark.png)

## Features

### Markdown reader
- The finished page beside the source, updated while you type, or alone in **Reading View**
- Separate colors for headings, links, quotes, code and file paths
- Pictures from your project. Remote pictures are never loaded
- Links to other Markdown files of the project open in the editor

### HTML, CSS and JavaScript preview
- Right-click a tab and choose **HTML Preview** to see the finished page in its own window
- Follows unsaved changes in the HTML, CSS, JavaScript and SVG files you have open
- Phone, tablet and full width at a click
- JavaScript stays off until you allow it, and the page cannot load anything from the network

### Code and data tools
- **JSON:** format, minify, validate, escape and unescape
- **XML:** format and validate
- **Base64 and URL:** encode and decode
- Syntax colors for 171 modes, so code is easy to read
- Everything runs on your Mac. A tool that finds an error leaves your text as it was

### Folders and tabs
- Folder sidebar with **⌘B**: one click opens a file, and you drag its edge to resize it
- Tab groups with a name and one of five colors. Click the name to fold a group, drag tabs to add them
- Groups come back when you reopen the app
- The middle mouse button closes a tab
- Drag the line between two files, or between source and page

### On your Mac
- Quick commands in the menu bar
- A warm dark gray theme that is easier on the eyes than black
- A backup of the previous version when you save, on by default
- Signed updates that ask before the first check and never install by themselves

### And the everyday editor
Tabs, split view, macros, sessions, search and replace in folders, file comparison, a log viewer, large files,
crash recovery and menus in 12 languages.

## Privacy and security

- It loads no plugins and sends no telemetry.
- Only the update check uses the network by itself, and it asks you first.
- Unsaved text and backups are stored on your Mac as plain text. See [SECURITY.md](SECURITY.md) before you work with secrets.

Found a vulnerability? [Report it privately on GitHub](https://github.com/1kenz/DNZNotepad/security/advisories/new) if it is serious, otherwise [open a pull request](https://github.com/1kenz/DNZNotepad/pulls). See [SECURITY.md](SECURITY.md) for what to include.

## Install

Download [DNZ Notepad 0.1.0](https://github.com/1kenz/dnz-releases/releases/tag/dnz-notepad-v0.1.0) for Macs with Apple silicon and macOS 14 or later. It is an early preview.

1. Open the `.dmg` file and drag DNZ Notepad to Applications.
2. Open it once. macOS blocks it, because this version is not notarized by Apple.
3. If you trust the download, go to **System Settings → Privacy & Security** and click **Open Anyway**.

## Build on macOS

You need a Mac with Apple silicon, macOS 14 or later, Rust 1.95 or later, Python 3 and the full version of Xcode.

```sh
git clone https://github.com/1kenz/DNZNotepad.git
cd DNZNotepad
xcodebuild -downloadComponent MetalToolchain
scripts/fetch.sh
scripts/gpui.sh build
scripts/package-gpui.sh
open "dist/gpui/DNZ Notepad.app"
```

Tests: `cargo test --locked` for the core and `scripts/gpui.sh test` for the editor.

## License and credits

DNZ Notepad is based on [NotepadRR](https://github.com/0xymg/notepadrr) 1.0.3 by Yunus Melih Gözütok, who wrote nearly
all of the editor. Added here: the Markdown and HTML previews, the JSON, XML, Base64 and URL tools, tab groups, menu
bar commands and signed updates.

MIT. © 2026 Yunus Melih Gözütok for NotepadRR, © 2027 DNZ Security & Software for the additions. See
[LICENSE](LICENSE), [UPSTREAM.md](UPSTREAM.md) and [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt).

DNZ Notepad is not affiliated with Notepad++ or NotepadRR.
