# The contract between Rust and the UI

`ui/src/api.ts` is the typed list of every command and event, and `src-tauri/src/ipc.rs` is its counterpart. Change both in the same commit. This page holds what the types cannot say.

## Shape of the traffic

- **Events carry a tab number, not a document.** Tauri delivers events by evaluating script, which is slow for large payloads. After `document_opened` or `document_updated` the UI fetches the document with the `document` command.
- **Field names are camelCase** in JSON, for both arguments and results. Command and event names are snake_case.
- **Commands do not reject for expected failures.** A missing file is a `Document` with a `problem`; a link that cannot be followed is `{ kind: "failed" }`. A rejection means a bug.
- **`revision`** grows with every render of a tab. Responses can overtake each other, so the UI drops any document older than the one it shows.

## Who owns what

| State | Owner |
|---|---|
| Which tabs exist, their path, content and remote-image permission | Rust |
| Tab order, the active tab, back/forward history, scroll position while open | UI |
| Recent files, saved positions, text size, editor | Rust, in one JSON file |
| Whether a path may be opened | Rust |

`open_paths` and `navigate` accept only paths that Rust has already handed to the UI: recent files and documents opened in this session. A compromised page therefore cannot read arbitrary files through them. Drops, dialogs, arguments and "opened" events never pass through the UI.

## HTML that the core produces and the UI relies on

| Markup | Meaning |
|---|---|
| `data-sourcepos="3:1-5:20"` on block elements | Source lines, used for reading position and to keep the page still during live reload |
| `id="md-…"` | Every id from the document, including headings, footnotes and raw HTML. App ids never start with `md-` |
| `<a href="…">` | The link exactly as written, after sanitizing. The UI passes the `href` to `follow_link` untouched |
| `<details class="md-frontmatter"><summary>…</summary>…` | Frontmatter |
| `<div class="md-code" data-lang="rust"><pre><code>…</code></pre></div>` | Every code block. The UI adds the copy button |
| `<span class="hl-…">` | Highlighted token. The short list of classes is in `crates/markduck-core/src/highlight.rs` |
| `<span class="md-math">TeX</span>`, `<div class="md-math md-math-display">TeX</div>` | Math source as text, rendered by KaTeX. On failure the source stays |
| `<div class="md-mermaid"><pre><code>source</code></pre></div>` | A diagram to draw |
| `<div class="md-mermaid md-mermaid-blocked">…` | A diagram that mentions a remote address, not drawn until remote images are allowed. Counted in `remoteImages` |
| `<span class="md-remote-image" data-src="…">alt</span>` | Placeholder for a blocked remote image |
| `<div class="md-alert md-alert-note"><p class="md-alert-title">Note</p>…` | GitHub alerts: `note`, `tip`, `important`, `warning`, `caution` |
| `<div class="md-table"><table>…` | Wrapper that scrolls sideways |
| `<input type="checkbox" disabled>` in `li.md-task` | Task list item |
| `<section class="md-footnotes">` | Footnotes |

## Local images

Local images are requested through the `mdimg` scheme: `mdimg://localhost/<tab>/<encoded path>` on macOS and Linux, `http://mdimg.localhost/<tab>/<encoded path>` on Windows. The handler in Rust resolves the path against the tab's document, refuses network paths, and returns only known image types.

## Showing the window

The window starts hidden. The UI attaches its listeners, calls `ready`, puts the HTML in the page and calls `painted`; Rust then shows the window. Do not wait for `requestAnimationFrame` before `painted`: a hidden webview may never run it. A one-second timer in Rust shows the window regardless.

Calling `ready` again, for example after the page was reloaded, returns every open document with its HTML once more. `mark` takes names made of letters, digits and `-`; others are ignored.

A link opened in a new tab arrives as an opened document that is not activated. If its file already has a tab, that tab is activated instead.
