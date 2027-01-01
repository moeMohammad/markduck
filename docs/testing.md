# Testing

| Layer | Tests | Where it runs |
|---|---|---|
| Core | Unit tests, CommonMark and GitHub examples, snapshots, hostile and slow documents | CI on all three systems |
| App, Rust side | Unit tests: tabs, watcher, links, paths, images, store, editors | CI on all three systems |
| Page | Unit tests (Vitest), and the built page in Chromium and WebKit (Playwright) | CI on Linux |
| Real app | The program itself, driven through WebDriver | CI on Linux |
| Packages | Install, start, open a second file, remove | Release workflow on all three systems |
| By hand | What a script cannot judge | A person, before a release |

## The quick ones

```sh
cargo test --workspace
npm run typecheck
npx vitest run
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
```

`cargo test` needs a folder `dist` with an `index.html`, or Tauri's build script stops. `npm run build` creates it.

**Platform-specific code** is compiled only on its own system. Code under `cfg(windows)` or `cfg(target_os = "macos")` is not even type-checked on Linux; CI is the first to see it.

### Core

- `tests/spec.rs` runs the examples of the CommonMark and GitHub specifications. The few that come out differently on purpose are listed there with the reason, and the list must match exactly. The CommonMark sections about raw HTML are left out, because passing HTML through unchanged is what MarkDuck does not do.
- `tests/snapshots.rs` compares the output for the documents in `fixtures/`. After an intended change, write new ones and read the difference:

  ```sh
  INSTA_UPDATE=always cargo test -p markduck-core --test snapshots
  git diff crates/markduck-core/tests/snapshots
  ```

- `tests/hostile.rs` and `tests/limits.rs`: see [security.md](security.md#how-it-is-tested).

To see the HTML for a file:

```sh
cargo run -p markduck-core --example render -- file.md
```

## The page

The built page runs under the real security policy, with a stand-in for Rust (`ui/tests/backend.ts`). Some of the tests use the output of the real core, made by the `render` example:

```sh
cargo build -p markduck-core --example render
npx playwright install chromium webkit                  # once
MARKDUCK_RENDER=target/debug/examples/render npm run test:ui
```

Without `MARKDUCK_RENDER`, those tests are skipped. To use the installed Chrome and skip the download:

```sh
UI_CHANNEL=chrome MARKDUCK_RENDER=target/debug/examples/render npx playwright test --project=chromium
```

Playwright has WebKit only for some distributions, and Fedora is not among them. Leave that project to CI there.

## The real app

`e2e/` starts the app, talks to its page through WebKitGTK's WebDriver, and presses real keys. It has its own X server and session bus, so it does not disturb your desktop.

```sh
npm run build
cargo build -p markduck --profile fast --features custom-protocol
e2e/run.sh                    # all
e2e/run.sh -t 'live reload'   # only tests whose name matches
```

It needs `WebKitWebDriver`, `Xvfb`, `openbox`, `xdotool`, ImageMagick, `dbus-run-session` and Node.js. On Fedora it is easier to keep them in a container. Save this as `Containerfile`:

```dockerfile
FROM registry.fedoraproject.org/fedora:45
RUN dnf -y install --setopt=install_weak_deps=False \
      webkit2gtk4.1 webkitgtk6.0 gtk3 xorg-x11-server-Xvfb xdotool ImageMagick openbox \
      dbus-daemon xdg-utils google-noto-sans-vf-fonts google-noto-sans-mono-vf-fonts \
      google-noto-color-emoji-fonts adwaita-icon-theme nodejs npm procps-ng python3 file \
      desktop-file-utils \
 && (dnf -y install webkit2gtk-driver || dnf -y install '*/WebKitWebDriver' || true) \
 && dnf clean all
```

Build the image once, then run the tests in it. The app is built outside, so the container must not have an older glibc than your system:

```sh
podman build -t markduck-test -f Containerfile
podman run --rm --security-opt label=disable --shm-size=512m -v "$PWD:/w" -w /w markduck-test e2e/run.sh
```

Screenshots are written to `e2e/out/`.

## The packages

Each script installs a package the way a user does, checks the file types, opens a document, opens a second one from another launch, and removes it. It looks for a coloured square on a screenshot, because a window title alone would be right even for an empty page.

```sh
packaging/tests/linux.sh fedora:45 packaging/out/MarkDuck_1.0.0_x86_64.rpm      # needs podman or docker
packaging/tests/linux.sh ubuntu:24.04 packaging/out/MarkDuck_1.0.0_amd64.deb
packaging/tests/linux.sh arch packaging/out/MarkDuck_1.0.0_x86_64.AppImage
```

The first argument is `fedora:…`, `tumbleweed`, `debian:…`, `ubuntu:…` or `arch`. Screenshots and times are in `packaging/out/tests/`.

`packaging/tests/macos.sh` and `windows.ps1` install and remove the app on the computer they run on, and the Windows one also changes registry entries. They are meant for GitHub's runners.

### Updates

`packaging/tests/update.mjs` builds MarkDuck twice, once as version 0.9.0, and lets the old one update itself from a server on the same computer: it waits for the offer in the menu, chooses it, and checks that the new program runs with the same file. Both builds use a throwaway key.

```sh
node packaging/tests/update.mjs build binary rpm      # the .rpm needs nfpm
podman run --rm --security-opt label=disable --shm-size=512m -v "$PWD:/w" -w /w markduck-test \
  packaging/tests/update.sh rpm                       # or binary, deb, appimage
gh workflow run updates.yml                           # on all three systems
```

In a container there is nobody to type a password, so `pkexec` is replaced there. The real dialog is a check by hand. So is the menu entry on macOS, because GitHub's Macs let no script click; there the test quits MarkDuck and runs the command for the restart itself.

## Platforms

What has been checked, and how:

| System | Automatic | By hand |
|---|---|---|
| Fedora 45, KDE, Wayland, NVIDIA | All layers, package tests in a container | Started on the real desktop; the list below is not finished |
| openSUSE Tumbleweed | `.rpm` | no |
| Debian stable, Ubuntu 22.04, 24.04, 26.04 | `.deb`; Ubuntu also runs CI | no |
| Arch | AppImage | no |
| macOS 26, Apple silicon | Rust tests, `.dmg` | no |
| macOS, Intel | Only `--version`, if the runner has Rosetta | no |
| Windows Server 2025 | Rust tests, installer | no |
| Windows 10, Windows 11 | no | no |
| GNOME and other desktops | no | no |

The Linux package tests run in containers, under X11 and with software rendering. They do not show how the app behaves with a real graphics driver or under Wayland.

## By hand

For each system, before a release. [TODO.md](../TODO.md) says which of these have never been done.

- [ ] Install as the README says, including the warning for unsigned apps
- [ ] Double-click a Markdown file, with MarkDuck chosen as the default
- [ ] "Open with MarkDuck" with one file and with several
- [ ] Open a file while MarkDuck is running: the window comes to the front
- [ ] Drag a file onto the window
- [ ] Change between light and dark while a document with a diagram is open
- [ ] Save the file in an editor and watch it reload
- [ ] Open in editor, for the first time and again
- [ ] Copy a code block, close MarkDuck, paste
- [ ] Print, and save as PDF, a document with code, a table, math and a diagram
- [ ] Follow a web link, a link to another document and a link to a folder
- [ ] A second monitor with a different scale
- [ ] The main actions with a screen reader: VoiceOver, Narrator or Orca
- [ ] An update from the version before, with the password dialog for `.rpm` and `.deb`
- [ ] Uninstall: nothing is left in the menus of the file manager
