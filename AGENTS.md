# Instructions for coding agents

MarkDuck is a desktop Markdown reader for macOS, Linux and Windows: Tauri 2, a Rust core that turns Markdown into safe HTML, and a plain TypeScript page in the web engine of the system. It is a reader and nothing else. The document is the interface: do not add features that slow down opening a file or distract from reading, and check [scope](docs/product.md#scope) before proposing one.

## Map

| Path | What |
|---|---|
| `crates/markduck-core/` | Markdown to sanitized HTML. No Tauri, no file access |
| `src-tauri/src/` | The app: tabs, watcher, links, images, stored state, window, commands |
| `ui/src/` | The page. No framework |
| `ui/unit/`, `ui/tests/`, `e2e/` | Vitest, Playwright, and WebDriver against the real app |
| `fixtures/`, `fixtures/hostile/` | Documents for the tests |
| `packaging/` | Packages, version, notices, release notes, package tests |
| `docs/` | How it works. [docs/README.md](docs/README.md) is the index |

## Read before you change

| You are touching | Read first |
|---|---|
| Anything a document can contain, links, images, CSP, capabilities | [security.md](docs/security.md) |
| A command, an event, or HTML classes and ids | [ipc.md](docs/ipc.md) |
| Startup, live reload, tabs, stored state | [architecture.md](docs/architecture.md) |
| Updates, `latest.json`, package names, the signing key | [updates.md](docs/updates.md) |
| Behaviour a user can see | [product.md](docs/product.md) |
| CSS, colours, texts of messages | [design.md](docs/design.md) |
| Something that behaves oddly in one engine | [web-engines.md](docs/web-engines.md) |
| File types, installers, desktop entries | [packaging.md](docs/packaging.md), [platforms.md](docs/platforms.md) |
| Dependencies or Tauri versions | [versioning.md](docs/versioning.md) |

If a change makes a page wrong, correct the page in the same commit. Each fact has one home; link to it, do not repeat it.

## Verify

Fast loop, for every change:

```sh
npm run build                                   # types, and dist/, which cargo needs
npx vitest run
cargo fmt --all --check
cargo test --workspace --locked
```

Before you call it done:

```sh
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo build -p markduck-core --example render
UI_CHANNEL=chrome MARKDUCK_RENDER=target/debug/examples/render npx playwright test --project=chromium
cargo build -p markduck --profile fast --features custom-protocol && e2e/run.sh
```

`e2e/run.sh` needs tools that may be missing; [testing.md](docs/testing.md#the-real-app) has a container for it. After a change to updates or packages, also run [the update test](docs/testing.md#updates). Without `UI_CHANNEL`, Playwright uses the browsers it downloads. Say which of these you did not run.

After an intended change of the HTML output: `INSTA_UPDATE=always cargo test -p markduck-core --test snapshots`, then read the diff of the snapshots.

## Install after every change

When you have changed the app and the checks above pass, build it and install it on this machine, without being asked:

```sh
packaging/install-local.sh
```

- This is the last step of every task that changes `crates/`, `src-tauri/`, `ui/src/` or a dependency. Changes that only touch docs, tests or CI do not need it.
- It builds the working tree, installs to `~/.local` for the current user and needs no password. Do not use `sudo`, and do not install the `.rpm` next to it.
- If a check fails, do not install. Say so, and leave the version that works in place.
- Do not start or close MarkDuck for the user. A window that is open keeps the old version until it is closed; the script says when that is the case.
- Tell the user in one line what you installed. `~/.local/bin/markduck --version` shows the version.
- On macOS and Windows the script stops. There, build with `npx tauri build` and name the package that came out.
- The installed copy updates itself when a release with a higher version appears, and then no longer contains unreleased work. Run the script again in that case.

## Hard rules

1. **Sanitizing is the last step.** Nothing may change the HTML between `sanitize.rs` and the page. New markup needs an entry in the allowlist and a test.
2. **No new network access.** The only request of its own is the one for updates ([updates.md](docs/updates.md)), made by Rust and never by a document. No telemetry, no font or library from the internet. Nothing remote loads before **Load images**.
3. **The page gets no new powers.** No file, shell or network plugin in `capabilities/default.json`. Decisions about paths and links are made in Rust.
4. **Never weaken the CSP.** No `unsafe-eval`, no `unsafe-inline` for scripts, no further remote sources, no `dangerousDisableAssetCspModification` for `script-src`.
5. **The contract has two sides.** Change `ui/src/api.ts` and `src-tauri/src/ipc.rs` together. A new command also goes into `src-tauri/build.rs` and `capabilities/default.json`.
6. **Ids from documents start with `md-`, ids of the app never do.** Class names in documents come only from the core.
7. **No UI framework**, and no new dependency without a reason. After any change of a dependency run `node packaging/notices.mjs`.
8. **Never make MarkDuck the default application** for a file type, on any system.
9. **Never touch a network path** (`\\server\share`) that a document names, not even to check whether it exists.
10. **Never break updates.** The public key, the address of `latest.json` and the names of its entries are in every installed copy. Never commit, print or replace the private key.
11. **Do not tag, publish, push or change GitHub settings** unless you are asked to. Do not change the version by hand; `packaging/set-version.mjs` does it.

A new way to attack belongs in `fixtures/hostile/` first, and is fixed after that.

## Gotchas

- Code under `cfg(windows)` and `cfg(target_os = "macos")` is not compiled on Linux at all. Look at CI after a push, for all three systems, and say that it is unverified until then.
- `cargo test` fails without `dist/index.html`.
- `cargo build` without `--features custom-protocol` makes an app that shows an empty window, because it looks for the development server.
- The CSP does not block remote images, since **Load images** needs them. The core does.
- `requestAnimationFrame` may never run in a hidden window. Nothing before `painted` may wait for it.
- Live reload compares new HTML with the previous HTML, not with the live page. Anything the page adds to the document (buttons, formulas, drawings) must survive a patch.
- Responses can overtake each other. Compare `revision` before you use a document.
- Editors replace files instead of writing to them. That is why folders are watched, not files.
- WebKit has no scroll anchoring; `scroll.ts` does it. The Custom Highlight API may be missing; `find.ts` has a second way.
- Tests in Chromium say little about WebKitGTK. Playwright's WebKit does not run on Fedora; CI has it.
- The `gtk` crate must have the version that Tauri uses. `tauri` and the `@tauri-apps/*` packages must have the same minor version.
- On Linux, desktop file, program name and `StartupWMClass` must all be `markduck`, or KDE shows no icon.
- Do not use Tauri's `fileAssociations`: it takes over the default on Windows.
- Rust panics must unwind (`panic = "unwind"`), because one bad document must not end the app.
- Programs started from the AppImage must go through `children.rs`, or they load its libraries.
- `APPIMAGE` is inherited by everything started from another AppImage. Ask `appimage::current()`, not the variable.
- `CHANGELOG.md` is read by `packaging/release-notes.mjs`. Keep the `## [x.y.z]` headings and the links at the end.

## Conventions

- Comments explain why, in a sentence or two. Do not describe what the code says already, and do not mention tasks, conversations or former versions.
- Commit subjects are short and say what changed, with an area in front if it helps: `core: …`, `app: …`, `UI: …`. No generated trailers.
- Add what a user notices to `CHANGELOG.md` under `Unreleased`, in the words of a user.
- Report honestly. Do not write that something works on a system where nobody has tried it.
- More: [development.md](docs/development.md#conventions).
