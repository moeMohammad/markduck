# Architecture

MarkDuck is a Tauri 2 app: a Rust program that owns the files, and a page in the web engine of the system that shows them. Markdown becomes finished, sanitized HTML in Rust. The page is plain TypeScript without a UI framework, because the interface is a tab strip, a panel, a bar and a menu.

```mermaid
flowchart TB
  sources["Arguments, second launch, drop, dialog, macOS opened event"]

  subgraph app["Rust: src-tauri"]
    documents["documents.rs: tabs, loading, revisions"]
    watcher["watcher.rs"]
    store["store.rs: state.json"]
    ipc["ipc.rs: commands and events"]
    images["images.rs: mdimg scheme"]
  end

  subgraph core["Rust: markduck-core"]
    render["decode, parse, highlight, sanitize"]
  end

  subgraph ui["Web view: ui"]
    accept["document.ts: build or patch the page"]
    extras["KaTeX and Mermaid, on demand"]
    chrome["tabs, outline, find, menu"]
  end

  sources --> documents
  watcher -->|file changed| documents
  documents -->|bytes| render
  render -->|safe HTML, outline| documents
  documents --> store
  documents <--> ipc
  ipc <-->|commands and events| accept
  accept --> extras
  accept --> chrome
  images -->|local pictures| accept
```

The contract between the two halves has its own page: [ipc.md](ipc.md). What keeps a hostile document harmless is in [security.md](security.md).

## Repository

| Path | Content |
|---|---|
| `crates/markduck-core/` | Markdown to safe HTML. Knows nothing of Tauri, windows or the file system |
| `src-tauri/` | The desktop app |
| `ui/` | TypeScript and CSS, with `unit/` and `tests/` |
| `fixtures/` | Sample documents for tests; `fixtures/hostile/` holds the malicious ones |
| `e2e/` | Tests that drive the real app |
| `packaging/` | Packages, version, notices, release notes, and tests of the packages |
| `.github/` | CI and release workflows |

## The core

`render(bytes, options)` in `crates/markduck-core/src/lib.rs` runs these steps:

1. **`decode.rs`**: bytes to text, with a notice when the encoding was a guess.
2. **`parse.rs`** and **`dollars.rs`**: comrak builds the tree. Where comrak took money or shell variables for math, the dollar signs are escaped and the text is parsed again.
3. **`html.rs`**: writes the HTML. It uses `highlight.rs` (syntect with a short list of classes), `raw_html.rs` (rewrites HTML from the author), `images.rs` and `mermaid.rs` (hold back what is remote) and `outline.rs`.
4. **`sanitize.rs`**: an allowlist over the finished HTML. It is always the last step.

The result holds the HTML, the outline, the title, the number of blocked remote images, whether there is math or a diagram, and notices. Rendering runs in a thread with a large stack. A panic in a library becomes a document with a notice and does not end the app.

## The app

| Module | Task |
|---|---|
| `main.rs`, `cli.rs` | Read the arguments, start rendering, start Tauri |
| `forward.rs` | Linux: hand the files to a running MarkDuck over D-Bus before GTK is loaded |
| `app.rs` | Plugins, window events, second launch, drops, macOS "opened" event |
| `documents.rs` | The tabs: which file, which content, which revision |
| `watcher.rs` | Notices changes on disk |
| `store.rs` | What is remembered between starts |
| `ipc.rs` | Every command the page may call |
| `window.rs` | Creates the window; blocks navigation and new windows |
| `links.rs`, `paths.rs`, `images.rs` | Decide what a link or an image may reach |
| `editor.rs`, `desktop_entry.rs`, `children.rs` | Pick and start an editor; clean the environment of child processes |
| `appimage.rs` | Linux: which AppImage this is, and **Add to file manager** |
| `updates.rs` | Looks for a new version, installs it, and restarts: [updates.md](updates.md) |
| `menu.rs` | macOS: the menu bar |
| `timing.rs` | `MARKDUCK_TIMING`, see [performance.md](performance.md) |

All ways of opening a file end in `Documents::open`. It decides whether the file has a tab already, and it is the only place that does.

## The page

| Module | Task |
|---|---|
| `main.ts` | Start: listeners, `ready`, first document, `painted` |
| `api.ts` | Types of all commands and events |
| `state.ts` | The state of the page, with a small publish and subscribe |
| `document.ts` | Shows a document: builds it, or patches the one that is there |
| `align.ts`, `patch.ts`, `sources.ts` | Live reload: which blocks changed, replaced with idiomorph |
| `scroll.ts`, `history.ts` | Reading position, keeping the text still, back and forward |
| `find.ts`, `search.ts` | Find |
| `tabs.ts`, `labels.ts`, `outline.ts`, `menu.ts`, `updates.ts`, `contextmenu.ts`, `screens.ts`, `toast.ts`, `about.ts` | The parts you see |
| `commands.ts`, `shortcuts.ts`, `keys.ts` | One list of commands for the menu, the keyboard and the macOS menu bar |
| `links.ts`, `images.ts`, `copy.ts`, `print.ts`, `textsize.ts` | What their names say |
| `math.ts`, `mermaid.ts`, `theme.ts` | KaTeX and Mermaid, loaded only when a document needs them |

## Startup

Two things happen at the same time: Rust renders the file, and the web engine starts with a hidden window.

1. `main.rs` reads the arguments. On Linux, if MarkDuck is already running, `forward.rs` sends it the files and the new process ends here.
2. Rendering starts in its own thread, before Tauri does.
3. The hidden window is created with the background colour of the theme.
4. The page calls `ready` and gets the finished documents. Rust waits up to 5 s for the first file and 0.3 s for the rest; a file that is not done by then arrives as an event.
5. The page puts the text in place and calls `painted`. Rust shows the window.
6. Math and diagrams are drawn after that.
7. Three seconds later, at most once a day, `updates.rs` looks for a new version.

If the page has not called `painted` after one second, the window is shown anyway.

## Live reload

`watcher.rs` watches folders and not files, because many editors save by putting a new file in the place of the old one. It follows symbolic links and also watches where they lead. It waits until events have settled for 100 ms, at most 500 ms, and gives a file that vanished or was emptied 500 ms to come back.

`documents.rs` reads the file and stops if the content is the same. Otherwise it renders, raises the revision and sends `document_updated`. The page compares the new HTML with the HTML it got before, not with the live page, which by now also holds copy buttons, formulas and drawings. Only blocks that differ are touched.

If a folder cannot be watched, for example because the inotify limit is reached, a notice above the document says so and `Ctrl+R` still works.

## When the page dies

A document can need more memory than the web process gets. The web engine then ends that process and would leave a dead picture. `window::revive` replaces the document that was showing with a problem and loads the page again, which asks `ready` for all tabs once more. Retry on the problem screen tries the document again. WebKitGTK and WKWebView report this; on Windows, WebView2 shows its own error page.

## State

[ipc.md](ipc.md#who-owns-what) lists which side owns what.

`store.rs` keeps recent files, reading positions, text size, editor and the choice about updates in one JSON file. It writes 0.8 s after a change and when the app quits, first to a temporary file that then replaces the old one. A file that cannot be read is kept as `.bak`, and MarkDuck starts with defaults. Where the file is: [platforms.md](platforms.md#files-on-disk).

## Dependencies

Why these and not others:

| Library | Reason |
|---|---|
| comrak | CommonMark and all of GitHub's extensions, with source positions, which live reload and reading positions need |
| syntect, two-face | Highlighting in Rust, so the text arrives finished; two-face adds languages such as TypeScript and TOML |
| ammonia | A sanitizer that works on a parsed tree like a browser's |
| notify | File events on all three systems |
| tauri-plugin-updater | Downloads, checks signatures, and replaces the app on macOS and Windows |
| KaTeX | Fast, with no `eval` |
| Mermaid | What GitHub uses. By far the largest part of the page, so it is loaded only for a diagram |
| idiomorph | Changes a page in place and keeps what did not change |

Everything ships inside the app. How versions are chosen: [versioning.md](versioning.md).
