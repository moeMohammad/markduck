# Packaging

| File | Made by | Installs to |
|---|---|---|
| `MarkDuck_<version>_universal.dmg` | Tauri | `/Applications`, by dragging |
| `MarkDuck_<version>_x64-setup.exe` | Tauri, NSIS | `%LOCALAPPDATA%\MarkDuck`, for the current user |
| `MarkDuck_<version>_x86_64.rpm` | nfpm | `/usr/bin/markduck` |
| `MarkDuck_<version>_amd64.deb` | nfpm | `/usr/bin/markduck` |
| `MarkDuck_<version>_x86_64.AppImage` | Tauri | nowhere |

Two more files and `latest.json` are there for [updates](updates.md): `MarkDuck_<version>_universal.app.tar.gz`, the macOS app, and `MarkDuck_<version>_x86_64.tar.gz`, the plain Linux program.

Configuration: `src-tauri/tauri.conf.json` with one more file per system, `packaging/nfpm.yaml`, `src-tauri/macos/Info.plist`, `src-tauri/windows/hooks.nsh` and `src-tauri/linux/`.

## Building the packages

```sh
npm ci
npx tauri build                                       # macOS: .app and .dmg for this processor. Windows: installer
npx tauri build --target universal-apple-darwin       # macOS: both processors, as published
packaging/build-linux.sh                              # Linux: .deb, .rpm, plain program and AppImage
packaging/build-linux.sh deb rpm                      # Linux: only these
```

The Linux script needs [nfpm](https://nfpm.goreleaser.com) on the `PATH`, or its path in `NFPM`. To wrap a program that is already built, set `BINARY`:

```sh
BINARY=target/fast/markduck packaging/build-linux.sh deb rpm
```

The results are in `packaging/out/`, which git ignores. Packages built on a new distribution need its glibc. The published ones are built on Ubuntu 22.04, the oldest system with WebKitGTK 4.1.

### Installing your own build

```sh
packaging/install-local.sh                            # Linux: build, and install to ~/.local
packaging/install-local.sh --remove
```

It needs no password and can replace a MarkDuck that is running. It uses the `fast` profile, which builds in well under a minute after the first time but makes a larger program than the published one. The copy updates itself to the next release.

How the packages are tested: [testing.md](testing.md#the-packages).

## Why nfpm for .deb and .rpm

Tauri can build both, but its packages had three faults. The desktop file is named `MarkDuck.desktop` while the app id of the window is `markduck`, so KDE shows no icon. They depend on a GStreamer plugin that MarkDuck does not use. And removing the `.rpm` leaves empty folders behind.

The `.rpm` depends on library names, such as `libwebkit2gtk-4.1.so.0()(64bit)`, because Fedora and openSUSE name the packages differently.

`build-linux.sh` builds the program once and wraps it three times. The `.deb` and `.rpm` must come before the AppImage, since Tauri rewrites a marker inside the program for that.

## File types

The extensions are `.md`, `.markdown`, `.mdown` and `.mkd`. **MarkDuck must never make itself the default**, and each platform needed its own way:

| System | How |
|---|---|
| Linux | `MimeType=text/markdown` in the desktop entry. `markduck-mime.xml` adds `*.mdown`, which the shared database lacks. No `mimeapps.list` is shipped |
| macOS | `Info.plist` claims `public.plain-text` as an alternate viewer. Naming the Markdown type made MarkDuck the default ahead of TextEdit, even as an alternate. The Markdown type is imported, not exported, because it belongs to someone else |
| Windows | `hooks.nsh` writes `OpenWithProgids`, `SupportedTypes` and a menu entry marked `NeverDefault`, all under `HKCU`. Tauri's `fileAssociations` setting stays unused, because it takes the type over |

What that means for users: [platforms.md](platforms.md#the-default-application).

## Third-party notices

`THIRD-PARTY-NOTICES.txt` holds the license texts of every library in the app: Rust crates, npm packages and the syntax definitions of two-face. It is part of every package. After any change to a dependency:

```sh
node packaging/notices.mjs            # write it
node packaging/notices.mjs --check    # is it up to date?
```

CI runs the check.

## Signing

The packages are not signed with a paid certificate, so macOS and Windows warn at the first start. The macOS app has an ad-hoc signature (`"signingIdentity": "-"`), without which Apple silicon would not run it at all. The `.rpm` and `.deb` have no signature either. This is about the first installation; updates are [signed with a key of our own](updates.md#why-it-can-be-trusted).
