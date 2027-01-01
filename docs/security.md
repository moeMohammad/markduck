# Security and privacy

To report a problem, see [SECURITY.md](../SECURITY.md).

## The promise

Every document is untrusted, wherever it came from. Opening one must never run code, contact a server, or change anything on the computer.

MarkDuck makes one network request of its own: once a day it looks for a [new version](updates.md), which can be switched off and has nothing to do with the open documents. Apart from that the network is used in two cases, both started by the user: **Load images** fetches the pictures of one document, and a click on a web link hands the address to the browser.

## What an attacker may try

| Attempt | Answer |
|---|---|
| Run script: `<script>`, event handlers, `javascript:` links, SVG, Mermaid or KaTeX options | Removed by the sanitizer; the content security policy would stop what remains |
| Report that the document was opened, by a remote picture, style, font or diagram | No remote address reaches the page before **Load images** |
| Get the Windows login by naming a network path (`\\server\share`, `file://server/…`), or through a symbolic link that leads to one | Such paths are never touched, not even to see whether they exist |
| Imitate the app, for example with a fake dialog | No styles, no classes except MarkDuck's own, no landmarks such as `<nav>` |
| Launch a program through a link | A local file that is not Markdown is shown in the file manager and never started |
| Hide where a link goes | The real destination is shown, with look-alike letters written out. Tooltips from the document exist only on pictures and `<abbr>`, and not inside links |
| Put a manipulated update in place of a real one | Every update must carry a signature made with our key, for exactly the version it claims to be: [updates.md](updates.md#why-it-can-be-trusted) |
| Freeze the app | Limits on size, nesting, time, diagrams and formulas, listed in [product.md](product.md#limits). If the page dies all the same, it is loaded again without that document |

Someone who can already change files or run programs as the user is outside this model. So is a hole in the web engine itself, although the layers below leave a document little to attack it with.

## Layers

### 1. The core

- **The sanitizer is the last step** (`sanitize.rs`). It works on the finished HTML, so a mistake in any earlier step is caught there. It is an allowlist: elements, attributes and classes that are not on it are dropped. Every id must begin with `md-`, which keeps a document from posing as an element of the app.
- **HTML from the author is written anew** (`raw_html.rs`) and not passed through.
- **Remote images** in `src`, `srcset` and `<source>` become placeholders without an address that the web engine would load.
- **Diagrams that could fetch something** are held back until images are allowed (`mermaid.rs`), because Mermaid can load pictures as well.

### 2. The page

- **Content security policy**, in `src-tauri/tauri.conf.json`: script only from the app itself, no `eval`, no connections, no frames, no forms.
- Two parts of it are wider than one would expect. Inline styles are allowed because KaTeX and Mermaid need them; for the same reason `dangerousDisableAssetCspModification` is set for `style-src`, since a nonce added by Tauri would switch inline styles off again. It must never be set for `script-src`. Pictures from the web are allowed because **Load images** needs them, so **the policy does not block remote images. The core does.**
- **Mermaid** runs with `securityLevel: "strict"`, and settings in a diagram cannot change that. The finished drawing is checked again before it goes into the page.
- **KaTeX** runs with `trust: false` and limits on size and macros.

### 3. The app

- The page may call MarkDuck's own commands and listen to its events, nothing else (`capabilities/default.json`). It has no access to files, the shell, the network or the updater; it may only ask Rust to install the update that Rust has found.
- Commands that take a path accept only paths that Rust has handed out before.
- Local images go through one handler (`images.rs`). It serves regular files that begin like a known picture format, with `nosniff`, and SVG with a policy that forbids everything. Network and device paths are refused, and so are symbolic links that lead to another machine or into an automatic mount (`/net`, `/afs`), because pictures load without a click. A document that is itself on a network share may show pictures from that same share.
- Web and mail addresses are parsed and written anew before the browser or mail program gets them, so that they mean what was shown. Of the fields of a `mailto:` link only recipients, subject and text are kept.
- The window cannot navigate away from the app's page or open another window (`window.rs`).
- The web engine runs in a private session, so it keeps no cookies or history.

## How it is tested

| Layer | Test |
|---|---|
| Core | `tests/hostile.rs` renders everything in `fixtures/hostile/`, and 400 shuffled mixtures of it, and looks for anything that is not allowed. Each module has its own unit tests |
| Page | `ui/tests/hostile.spec.ts` and `drawing.spec.ts` load the hostile documents under the real policy, in Chromium and WebKit |
| App | `e2e/hostile.test.mjs` opens them in the real app next to a server that counts connections: none before **Load images**, only pictures after |

The third test runs on Linux only. A new way to get something through belongs in `fixtures/hostile/` first, and is fixed after that.

## Known limits

- A document can show any picture on the computer that the user may read. It cannot send it anywhere.
- After **Load images**, the servers of these pictures see the request, as with any web page.
- The packages are [not signed](packaging.md#signing). `SHA256SUMS` protects against a broken download, not against someone who controls the release page. That concerns the first installation only; updates have a signature of their own.
- The AppImage carries its own WebKitGTK. Security fixes for it arrive only with a new MarkDuck release, which it then installs by itself. The `.rpm`, `.deb`, macOS and Windows versions use the web engine that the system updates.
- The Windows installer downloads the WebView2 runtime from Microsoft if it is missing.
- With `TAURI_WEBVIEW_AUTOMATION` set, which only the tests do, the session is not private, and MarkDuck does not look for updates.
