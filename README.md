<p align="center"><img src="docs/images/banner.jpg" alt="DNZ Notepad, a calm text editor for the Mac. A chameleon sleeps on a green stem."></p>

<p align="center">
  <a href="https://1kenz.github.io/dnz-notepad/">Website</a> ·
  <a href="docs/guide.md">Guide</a> ·
  <a href="SECURITY.md">Security</a> ·
  <a href="CHANGELOG.md">Changelog</a>
</p>

DNZ Notepad is a text editor for macOS with tabs, macros and the familiar Notepad++ menus. JSON, XML, Markdown
and HTML tools are built in, so there are no plugins to install or trust.

It is based on **[NotepadRR](https://github.com/0xymg/notepadrr)** by Yunus Melih Gözütok, who wrote nearly all of
the editor. [What DNZ Notepad adds](#what-dnz-notepad-adds) is listed below.

**Status:** in development. There is no ready-made download yet, so you build it yourself.

![Two files side by side in DNZ Notepad](docs/images/split.png)

## A tour

### One line in, a readable file out

Format, minify and validate JSON and XML. Key order, duplicate keys and numbers stay as you wrote them.

![A JSON file on one line becomes an indented file](docs/images/format-json.gif)

### Read Markdown beside its source

Press **⇧⌘V**. Headings, code and file paths have their own colors, and **Reading View** hides the source. HTML files
open as a finished page in a window of their own. Neither preview loads anything from the internet.

![Markdown source on the left and the finished page on the right](docs/images/markdown.png)

### Keep a project together

**⌘B** shows your folders, and one click opens a file. Give related tabs a group with a name and a color.

![Folder sidebar on the left, two tabs in a purple group called Notes](docs/images/workspace.png)

### See what changed, down to the word

![Two versions of a YAML file compared side by side](docs/images/compare.png)

### Light, dark or like your Mac

![The same two files in the dark theme](docs/images/dark.png)

## What DNZ Notepad adds

| | NotepadRR 1.0.3 | DNZ Notepad |
|---|---|---|
| Tabs, split view, macros, comparison, large files, crash recovery | ✓ | ✓, from NotepadRR |
| JSON and XML format and validation, Base64, URL encoding | | ✓ |
| Markdown preview with colors, and reading view | | ✓ |
| HTML, CSS and JavaScript preview | | ✓ |
| Named tab groups | | ✓ |
| Updates | Own update check | Signed feed, asks before the first check, never installs by itself |
| Quick commands in the macOS menu bar | | ✓ |
| Backup of the previous version on save | Optional | On by default |
| Packages for Intel Macs and Linux | ✓ | Not offered |

On an Intel Mac or Linux, or if you do not need the additions, NotepadRR is the better choice.

## Privacy and security

- It loads no plugins and sends no telemetry.
- Only the update check uses the network by itself, and it asks you first.
- Unsaved text and backups are stored on your Mac as plain text. See [SECURITY.md](SECURITY.md) before you work with secrets.

Found a vulnerability? [Report it privately on GitHub](https://github.com/1kenz/dnz-notepad/security/advisories/new) if it is serious, otherwise [open a pull request](https://github.com/1kenz/dnz-notepad/pulls). See [SECURITY.md](SECURITY.md) for what to include.

## Build on macOS

You need a Mac with Apple silicon, macOS 14 or later, Rust 1.95 or later, Python 3 and the full version of Xcode.

```sh
git clone https://github.com/1kenz/dnz-notepad.git
cd dnz-notepad
xcodebuild -downloadComponent MetalToolchain
scripts/fetch.sh
scripts/gpui.sh build
scripts/package-gpui.sh
open "dist/gpui/DNZ Notepad.app"
```

Tests: `cargo test --locked` for the core and `scripts/gpui.sh test` for the editor.

## License and credits

MIT. © 2026 Yunus Melih Gözütok for NotepadRR, © 2027 DNZ Security & Software for the additions. See
[LICENSE](LICENSE), [UPSTREAM.md](UPSTREAM.md) and [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt).

DNZ Notepad is not affiliated with Notepad++ or NotepadRR.
