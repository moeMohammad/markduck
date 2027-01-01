# Product

What MarkDuck is, what it leaves out, and how it behaves. The looks are in [design.md](design.md), the keyboard shortcuts in the [README](../README.md#keyboard-shortcuts).

## Principles

**The document is the interface.** A feature that slows down opening a file, or distracts from reading it, does not go in.

From that follows the rest:

- MarkDuck does one thing: it shows a Markdown file. It is not an editor or a notes app.
- It is quick to open and small to download. Speed and size have [budgets](performance.md).
- Opening a document is harmless. It never runs code and never contacts a server. [security.md](security.md) says how.
- It asks nothing: no settings window, no first-run dialog. The few choices there are live in the ⋯ menu.
- It stays out of the way of the system. It makes no file type its own, keeps itself up to date without a word, and is gone when its window closes.

## Scope

**Never:** editing, accounts, sync, telemetry, plugins, AI features, or a process that stays running after the window closes.

**Not there**, but not ruled out: custom themes or CSS, a theme switch, a folder sidebar, search across files, wiki links, session restore, Flatpak, reading from standard input, MDX, ARM builds for Linux and Windows. [TODO.md](../TODO.md) keeps the list of ideas.

## Window

There is one window with the title bar of the system, which shows the name of the active file. Its size and position are remembered. There is no toolbar.

Two buttons float at the top right: ☰ for the outline and ⋯ for the menu. They fade out while you scroll down and come back when you scroll up, move the pointer to the top, or reach them with the keyboard. A document without headings has no ☰.

The menu holds: Open, Find, Print, Open in editor, Change editor, Text size, Clear recent files, About. The Linux AppImage adds **Add to file manager** or **Remove from file manager**. Copies that can update themselves have **Update automatically**, and an entry at the top when a new version is there; ⋯ then has a small dot. On macOS the same commands are also in the menu bar.

Without a file, the window shows the duck, the line "Drop a Markdown file here", an **Open** button and up to five recent files.

## Tabs

| Action | Result |
|---|---|
| Open a file while MarkDuck is running | New tab, and the window comes to the front |
| Open a file that already has a tab | That tab is shown |
| Open several files at once | One tab each, the first one active |
| Close the last tab | The window closes and the app quits |
| Two tabs with the same file name | As many parent folders as needed are added to tell them apart |

The tab strip appears with the second tab. Tabs are reordered by dragging and closed with a middle click, their × or `Delete`. They are not restored at the next start, except when MarkDuck restarts for an update.

Two paths that lead to the same file, for example through a symbolic link, count as one file.

## Documents

| Feature | Behaviour |
|---|---|
| CommonMark and GitHub's extensions | Tables, task lists (read-only), strikethrough, autolinks, footnotes, alerts, emoji codes |
| Frontmatter | YAML (`---`) or TOML (`+++`), as a collapsed block above the text. It has to look like data, so a document can still begin with a horizontal rule |
| Code blocks | Highlighted, with a copy button on hover or focus |
| Math | `$…$`, `$$…$$` and `math` code blocks. Prices and shell variables such as `$10` or `$PATH` are told apart from formulas |
| Mermaid | `mermaid` code blocks, in the colours of the theme. A diagram that cannot be drawn shows its source and a short reason |
| Raw HTML | A safe subset, among it `<details>`, `<kbd>`, `<sub>`, `<sup>`, `<img>`, `<picture>` and `align` |
| Wide tables, code and formulas | Scroll inside their own box. The page never scrolls sideways |

MarkDuck differs from the specifications on purpose in a few places, mostly about raw HTML. `crates/markduck-core/tests/spec.rs` lists them.

### Files

- **Types:** `.md`, `.markdown`, `.mdown` and `.mkd` are offered to MarkDuck by the system. Any other text file can be opened with the dialog, by dropping it, or from the command line.
- **Encoding:** UTF-8, or UTF-16 with a byte-order mark. A few damaged characters in UTF-8 are replaced, and anything else is read as Windows-1252. In both cases a line above the text says so.
- **What cannot be opened** (missing, no permission, a folder, a binary file) gets a tab with one sentence and a **Retry** button. When a missing file appears, it opens by itself.

### Limits

These keep a huge or malicious document from freezing the app.

| Limit | What happens |
|---|---|
| File over 20 MB | MarkDuck asks before opening it |
| Text over 2 MB | Code is not highlighted |
| Line of code over 2,000 bytes, or more than 1.5 s of highlighting in one document | The rest stays without colours |
| More than 10 s of parsing | The source is shown as plain text, with a notice |
| Nesting deeper than 100 levels | Shown without further indentation |
| Diagram over 50,000 characters or 500 edges | Not drawn; the source is shown |
| Formula over 20,000 characters, or over 500 if it defines macros | Not typeset; the source is shown |
| Cells that span more than 100 columns or 1,000 rows, or 10,000 places in one document | Span less, or not at all |
| More than 100 references to one footnote | The further ones have no way back |
| Local image over 100 MB | Not shown |

### Live reload

A saved change appears about 0.1 s later. Only the changed parts of the page are replaced: the text at the top edge of the window stays where it is, open sections stay open, and unchanged diagrams are not drawn again. Editors that save by replacing the file work the same as those that write into it.

When the file is deleted, its text stays, with a small "This file no longer exists". When the file returns, reloading continues.

`Ctrl+R` reads the file again. It is meant for network drives, where the system may not report changes.

### Reading position

The positions in the last 100 files are remembered and restored on opening. A link to a heading takes priority.

## Links

| Link | Result |
|---|---|
| `#heading` | Scrolls there and adds a back step |
| Another Markdown file | Opens in the same tab, with back and forward. `Ctrl`+click or a middle click opens a new tab in the background |
| `http`, `https`, `mailto` | System browser or mail app |
| Any other local file, or a folder | Shown in the file manager, never launched |
| A network location such as `\\server\share` | Not followed; a message says so |
| Any other scheme | Does nothing |

The real destination of a link is shown at the bottom left while the pointer or the keyboard focus is on it. Look-alike letters in web addresses appear in their `xn--` form there.

## Images

**Local** images load by themselves, relative to the document.

**Remote** images are replaced by a placeholder with their description. One line above the text says "3 remote images blocked · **Load images**". A click loads them for this document until its tab is closed, also after a live reload. The choice is not remembered. A diagram that mentions a remote address is held back in the same way and counted with the images.

## Find

A small bar with the number of matches, previous, next and close. It ignores case, and matches can run across bold text and line ends, but not from one paragraph into the next. A match inside a collapsed section opens the section. Selected text becomes the search text when the bar opens.

MarkDuck brings its own find because the three web engines do not offer the same one.

## Outline

A panel on the right that lists the headings and marks the current section. It is closed at first. In a window narrower than 900 px it lies over the text, and closes after a jump or a click on the text.

## Open in editor

The first time, MarkDuck asks for an application and remembers it. It cannot use the system's default for Markdown, since that may be MarkDuck. It refuses to be picked itself. **Change editor** picks another one. On Linux, an application that runs in a terminal, such as Vim, is started in one.

## Print and PDF

The print dialog of the system, which also saves PDFs. The output is always light, without any part of the app, and with collapsed sections open. Page breaks avoid splitting code blocks, table rows, images and diagrams where possible.

## Updates

MarkDuck looks for a new version once a day and installs it where it can do so without a password. It never shows a message on its own. The details are in [updates.md](updates.md).

## Command line

```
markduck [FILE]...
  -h, --help
  -V, --version
```

Relative paths belong to the folder of the caller, also when MarkDuck is already running and the file goes to its window. `file://` addresses work too. `--` ends the options.
