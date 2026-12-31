# Development

## Setup

You need a stable Rust, Node.js 24 with npm, and the libraries of the web engine.

| System | Install |
|---|---|
| Fedora | `sudo dnf install webkit2gtk4.1-devel gcc gcc-c++ rust cargo rustfmt clippy nodejs npm` |
| Debian, Ubuntu | `sudo apt install build-essential libwebkit2gtk-4.1-dev librsvg2-dev`, then Rust from [rustup.rs](https://rustup.rs) and Node.js 24 from [nodejs.org](https://nodejs.org) |
| Arch | `sudo pacman -S --needed base-devel webkit2gtk-4.1 rust nodejs npm` |
| macOS | `xcode-select --install`, rustup, Node.js 24 |
| Windows | Visual Studio Build Tools with "Desktop development with C++", rustup, Node.js 24. WebView2 is part of Windows 11 and of current Windows 10 |

Development happens on Fedora, and CI builds on Ubuntu, macOS and Windows. The line for Arch has not been tried.

Building the AppImage, `.dmg` and installer needs nothing more; the `.deb` and `.rpm` need [nfpm](packaging.md#building-the-packages).

## Run

```sh
npm ci
npm run tauri dev                  # empty window
npx tauri dev -- -- "$PWD/file.md"        # with a file
```

The page reloads when something in `ui/` changes, and the app is rebuilt when something in Rust changes. If another MarkDuck is running, the new one hands its files over and ends, so close that one first.

## Commands

| Command | Does |
|---|---|
| `npm run build` | Checks the types and builds the page into `dist/` |
| `npm run typecheck` | Only checks the types |
| `npx vitest run` | Unit tests of the page |
| `npm run test:ui` | The page in browsers |
| `cargo test --workspace` | All Rust tests |
| `cargo build -p markduck --profile fast --features custom-protocol` | An optimised app in `target/fast/markduck`, quick to rebuild. Build the page first |
| `npx tauri build` | Packages: [packaging.md](packaging.md#building-the-packages) |

Without `custom-protocol`, a plain `cargo build` makes a program that looks for the page on the development server and shows an empty window if there is none.

Tests in detail: [testing.md](testing.md).

## Build profiles

| Profile | For | Notes |
|---|---|---|
| `dev` | Daily work | Dependencies are optimised, or highlighting would be very slow |
| `fast` | Trying the real thing, end-to-end tests | As fast as `release`, without link-time optimisation |
| `release` | Packages | Small. Panics unwind on purpose, so that one bad document does not end the app |

## Conventions

**Code**

- Rust is formatted with `rustfmt` and free of Clippy warnings. TypeScript is strict, with two spaces and double quotes.
- Comments say why, in a sentence or two. A workaround names the engine or system that needs it.
- Messages for users follow [design.md](design.md#words).
- A bug fix comes with a test that fails without it, where the bug can be reproduced in one.
- Spelling is British, except for "license".

**Where things belong**

- What a document may contain or reach is decided in Rust. The page only shows it.
- The page does not build HTML from strings that come from a document.
- Everything the two halves say to each other goes through `ui/src/api.ts` and `src-tauri/src/ipc.rs`; see [ipc.md](ipc.md).

**Commits** have a short subject that says what changed, with the area in front if it helps: `core: tell money from math`. A body is only needed when the reason is not obvious.
