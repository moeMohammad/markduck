# The contract between Rust and the UI

`ui/src/api.ts` is the typed list of every command and event, and `src-tauri/src/ipc.rs` is its counterpart. Change both in the same commit. A new command also has to be added to the `COMMANDS` list in `src-tauri/build.rs`, to `src-tauri/capabilities/default.json` and to `handler()` in `src-tauri/src/ipc.rs`. This page holds what the types cannot say.

## Shape of the traffic

- **Events carry a tab number, not a document.** Tauri delivers events by evaluating script, which is slow for large payloads. After `document_opened` or `document_updated` the UI fetches the document with the `document` command.
- **Field names are camelCase** in JSON, for both arguments and results. Command and event names are snake_case.
- **Commands do not reject for expected failures.** A missing file is a `Document` with a `problem`; a link that cannot be followed is `{ kind: "failed" }`. Three commands reject when the system refuses what was asked: `print`, `copy_text` and `set_file_manager`. The UI then says "That did not work. Please try again." Any other rejection is a bug.
- **The HTML is handed over once.** Rust does not keep it. Calling `document` again renders the kept text again.
- **`revision`** grows with every render of a tab. Responses can overtake each other, so the UI drops any document older than the one it shows.

## Who owns what

| State | Owner |
|---|---|
| Which tabs exist, their path, content and remote-image permission | Rust |
| Tab order, the active tab, back/forward history, scroll position while open | UI |
| Recent files, saved positions, text size, editor, whether to look for updates | Rust, in one JSON file |
| Whether a path may be opened | Rust |
| Which update exists, and how it is installed | Rust. The UI only shows `settings.updates` |

`open_paths` and `navigate` accept only paths that Rust has already handed to the UI: recent files and documents opened in this session. A compromised page therefore cannot read arbitrary files through them. Drops, dialogs, arguments and "opened" events never pass through the UI.

## HTML that the core produces and the UI relies on

| Markup | Meaning |
|---|---|
| `data-sourcepos="3:1-5:20"` on block elements | Source lines, used for reading position and to keep the page still during live reload |
| `id="md-…"` | Every id from the document, including headings, footnotes and raw HTML. App ids never start with `md-`. Links are written without the prefix (`href="#usage"`); Rust adds it when it follows them. Ids of headings are those of GitHub; a heading with only a picture has none there and gets `md-heading:1` |
| `<a href="…">` | The link exactly as written, after sanitizing, without its `title`. The UI passes the `href` to `follow_link` untouched |
| `<details class="md-frontmatter"><summary>…</summary>…` | Frontmatter |
| `<div class="md-code" data-lang="rust"><pre><code>…</code></pre></div>` | Every code block. The UI adds the copy button |
| `<span class="hl-…">` | Highlighted token. The short list of classes is in `crates/markduck-core/src/highlight.rs` |
| `<span class="md-math">TeX</span>`, `<div class="md-math md-math-display">TeX</div>` | Math source as text, rendered by KaTeX. On failure the source stays. `$$…$$` in the middle of a paragraph is a `span` with both classes |
| `<div class="md-mermaid"><pre><code>source</code></pre></div>` | A diagram to draw |
| `<div class="md-mermaid md-mermaid-blocked">…` | A diagram that mentions a remote address, not drawn until remote images are allowed. Counted in `remoteImages` |
| `<span class="md-remote-image" data-src="…">alt</span>` | Placeholder for a blocked remote image. An address that begins with `//` counts as `https://`. Images on network paths (`\\server`, `file://server`) get the same placeholder but are not counted in `remoteImages` and stay placeholders after **Load images** |
| `<div class="md-alert md-alert-note"><p class="md-alert-title">Note</p>…` | GitHub alerts: `note`, `tip`, `important`, `warning`, `caution` |
| `<div class="md-table"><table>…` | Wrapper that scrolls sideways |
| `<input type="checkbox" disabled>` in `li.md-task` | Task list item |
| `<sup class="md-footnote-ref"><a href="#fn:1" id="md-fnref:1:1">1</a></sup>` | A reference to footnote 1; the last number counts the references to the same footnote |
| `<section class="md-footnotes"><ol><li id="md-fn:1">…` | The footnotes. They are numbered, not named after the author's labels. Ids made from the text of a heading never contain a colon, so the two cannot collide. References after the hundredth to the same footnote have no `id` |
| `<a class="md-footnote-back" href="#fnref:1:1">` | The way back from a footnote, one for each of the first 100 references |

## Local images

Local images are requested through the `mdimg` scheme: `mdimg://localhost/<tab>/<encoded path>` on macOS and Linux, `http://mdimg.localhost/<tab>/<encoded path>` on Windows. Slashes in the path are encoded as well, or the web engine would resolve `../` itself. `?v=<time of the last change>` makes a changed picture load again. The handler in Rust resolves the path against the tab's document, refuses network paths, and returns only known image types.

## Updates

`settings.updates` is null for a copy that cannot update itself; the menu then has no entry for it. `next` arrives with a `settings_changed` event, often long after the start. `install_update` takes as long as the download and the question for a password, and does not reject when that fails or is cancelled. `restart` closes the window, so nothing after it runs. How it works: [updates.md](updates.md).

## Showing the window

The window starts hidden. The UI attaches its listeners, calls `ready`, puts the HTML in the page and calls `painted`; Rust then shows the window. Do not wait for `requestAnimationFrame` before `painted`: a hidden webview may never run it. A one-second timer in Rust shows the window regardless.

Calling `ready` again, for example after the page was reloaded, returns every open document with its HTML once more. `mark` takes names made of letters, digits and `-`; others are ignored.

A link opened in a new tab arrives as an opened document that is not activated. If its file already has a tab, that tab is activated instead.
