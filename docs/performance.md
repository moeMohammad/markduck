# Performance

## Targets and measurements

| Measure | Target | Measured |
|---|---|---|
| Start to readable text | under 500 ms | 288 ms; 362 ms with math and a diagram |
| Another file, app already running | under 150 ms | 37 to 103 ms |
| Render 100 KB in the core | under 30 ms | 5 to 19 ms, more with more code to highlight |
| `.exe`, `.rpm`, `.deb` | under 15 MB each | 5.1 MB, 6.2 MB, 6.2 MB |
| `.dmg`, both processors | under 25 MB | 12 MB |
| AppImage | under 100 MB | 82 MB, nearly all of it WebKitGTK |
| CPU while idle | practically none | about 0.1 % in a container without a GPU |
| Memory | no target | about 300 MB with the web engine's processes, in the same container |

`shown` marks the window appearing; on a computer without a GPU the first text can follow a little later. Measured from the pixels, in a container with software rendering:

| Document | Start to visible text |
|---|---|
| A few lines | 276 ms |
| README of Rust | 318 ms |
| README of React | 338 ms |
| `fs.md` of Node.js, 327 KB | 475 ms |

To get there, the first frame leaves out blocks far below the window, and background tabs are built when they are first shown.

**On macOS** nobody has measured a real computer yet. On GitHub's virtual Macs the page needs 1.2 to 1.5 s after the window was created, so the window appears empty after one second and the text follows about 0.4 s later. Showing the window at once and switching off WebKit's throttling of hidden pages were both tried there and made no difference, so the time goes into starting WebKit. **On Windows** the runner took about 0.5 s, and 7 s for the very first start after the installation.

Times are from one machine: Fedora 45 on Wayland, before version 1.0.0. **There are no measurements from real macOS or Windows computers.** The release workflow prints times from GitHub's runners, which say little about real ones.

The release workflow enforces the sizes. Nothing enforces the times, so measure when you change something that could cost some.

## Measuring

**Startup.** `MARKDUCK_TIMING=1` prints each step to standard error, in milliseconds since the process began:

```sh
MARKDUCK_TIMING=1 markduck file.md
```

`shown` is the moment when the window with its text appears. Any other value is the name of a file to append to, for launches whose standard error nobody sees, such as those from a file manager. A second launch reports `reopened`. On Linux the time before `main` is included, to within 10 ms; elsewhere the count begins at `main`.

Measure a release or `fast` build, several times, and not the first start after building or booting.

**Core.** Times for typical and for deliberately slow documents:

```sh
cargo run --profile fast -p markduck-core --example bench
```

## Where the time goes

- Rust renders the first file while the web engine starts, so rendering costs nothing extra as long as it is faster than the engine. The engine takes most of the time.
- A second launch on Linux hands over its files before GTK is loaded.
- KaTeX and Mermaid are loaded after the text is on the screen, and only when needed. Mermaid is most of the 2.9 MB of script; what every document loads is 56 KB.
- The HTML reaches the page through a command and not in an event, which Tauri would evaluate as a script.
- Highlighting is spread over up to eight threads.
- Live reload touches only the blocks that changed.

What bounds the worst case is listed under [limits](product.md#limits).
