<img src="src-tauri/icons/128x128@2x.png" alt="" width="96">

# MarkDuck

A small desktop app for macOS, Linux and Windows that opens a Markdown file quickly and makes it pleasant to read.

It is a reader, not an editor or a notes app. Keep writing in the editor you like; MarkDuck shows the result and follows along as you save.

| Light | Dark |
|---|---|
| ![A README in MarkDuck with the outline open, light theme](docs/images/light.png) | ![Math, a diagram and a table in MarkDuck, dark theme](docs/images/dark.png) |

## What it does

- Renders GitHub-flavored Markdown: tables, task lists, footnotes, alerts, emoji codes, highlighted code, math and Mermaid diagrams.
- Reloads when the file changes on disk, without moving the text you are reading.
- Opens several files as tabs in one window, and follows links between Markdown files with back and forward.
- Shows an outline, finds text, prints and saves as PDF, and opens the file in your editor.
- Follows the light or dark setting of the system.
- Remembers where you stopped reading.
- Keeps remote images blocked until you click **Load images**.

## Download

All files are on the [latest release page](https://github.com/moeMohammad/markduck/releases/latest). These are the names for version 1.1.0:

| System | File |
|---|---|
| macOS 13 or later, Apple silicon and Intel | [`MarkDuck_1.1.0_universal.dmg`](https://github.com/moeMohammad/markduck/releases/latest) |
| Windows 10 and 11, x86-64 | [`MarkDuck_1.1.0_x64-setup.exe`](https://github.com/moeMohammad/markduck/releases/latest) |
| Fedora, openSUSE and similar, x86-64 | [`MarkDuck_1.1.0_x86_64.rpm`](https://github.com/moeMohammad/markduck/releases/latest) |
| Debian, Ubuntu, Mint and similar, x86-64 | [`MarkDuck_1.1.0_amd64.deb`](https://github.com/moeMohammad/markduck/releases/latest) |
| Any other Linux, x86-64 | [`MarkDuck_1.1.0_x86_64.AppImage`](https://github.com/moeMohammad/markduck/releases/latest) |

On Linux, prefer the `.rpm` or `.deb`: they are much smaller than the AppImage and use the web engine that your system keeps up to date. They need glibc 2.35 or later, found in Ubuntu 22.04, Debian 12 and anything newer.

MarkDuck [updates itself](docs/updates.md). When a new version is there, the ⋯ menu offers to restart; otherwise it is used from the next start on. With the `.rpm` and `.deb` you click **Install version …**, because the system asks for your password. **Update automatically** in the same menu switches this off. Version 1.0.0 cannot do that yet: install this one over it once.

### Check the download

`SHA256SUMS` on the same page lists the checksum of every file. Download it into the same folder, then:

```sh
# Linux
sha256sum --check --ignore-missing SHA256SUMS

# macOS
grep universal.dmg SHA256SUMS | shasum -a 256 --check
```

```powershell
# Windows: compare this with the line in SHA256SUMS
Get-FileHash .\MarkDuck_1.1.0_x64-setup.exe
```

## Install

The macOS and Windows downloads are not signed with a paid certificate, so both systems warn before the first start. The steps below get past the warning. Check the download first if you want to be sure that it is the published file.

### macOS

1. Open the `.dmg` and drag MarkDuck to Applications.
2. Open MarkDuck. macOS says that it cannot verify the app. Close that message.
3. Go to **System Settings → Privacy & Security**, scroll down to the note about MarkDuck, and click **Open Anyway**.

Or remove the quarantine mark in a terminal instead of steps 2 and 3:

```sh
xattr -dr com.apple.quarantine /Applications/MarkDuck.app
```

### Windows

1. Run the `.exe`. If SmartScreen says "Windows protected your PC", click **More info**, then **Run anyway**.
2. The installer works for your user only and needs no administrator rights. If the WebView2 runtime is missing, it downloads it from Microsoft.

### Linux

```sh
sudo dnf install ./MarkDuck_1.1.0_x86_64.rpm                             # Fedora
sudo zypper install --allow-unsigned-rpm ./MarkDuck_1.1.0_x86_64.rpm     # openSUSE
sudo apt install ./MarkDuck_1.1.0_amd64.deb                              # Debian, Ubuntu, Mint
```

The AppImage needs no installation:

```sh
chmod +x MarkDuck_1.1.0_x86_64.AppImage
./MarkDuck_1.1.0_x86_64.AppImage
```

If something does not work, see [Troubleshooting](docs/troubleshooting.md).

## Open files

Drop a file on the window, press `Ctrl+O`, or use the right-click menu of your file manager:

- **macOS:** Open With → MarkDuck.
- **Windows 10:** Open with MarkDuck. **Windows 11:** the same entry is under **Show more options**; MarkDuck is also in the ordinary **Open with** list.
- **Linux:** MarkDuck is in the Open With choices. For the AppImage, choose **Add to file manager** in the ⋯ menu first.

Select several files to open one tab each. MarkDuck does not make itself the default application for Markdown. If you want it to be, choose it in the settings of your system.

From a terminal, on Linux:

```sh
markduck                  # empty window
markduck a.md b.md        # one tab each
markduck --version
```

On macOS the program is `/Applications/MarkDuck.app/Contents/MacOS/markduck`, on Windows `%LOCALAPPDATA%\MarkDuck\markduck.exe`. Neither is added to the `PATH`.

## Keyboard shortcuts

On macOS, use `Cmd` instead of `Ctrl`, except for `Ctrl+Tab`. Back and forward are `Cmd+[` and `Cmd+]`.

| Keys | Action |
|---|---|
| `Ctrl+O` | Open |
| `Ctrl+W` | Close the tab |
| `Ctrl+Tab`, `Ctrl+Shift+Tab` | Next, previous tab |
| `Ctrl+1` … `Ctrl+8`, `Ctrl+9` | Go to that tab, go to the last tab |
| `Ctrl+F` or `/` | Find |
| `Enter`, `Shift+Enter` | Next, previous match while typing in the find bar |
| `n`, `N` or `F3`, `Shift+F3` | Next, previous match |
| `Ctrl+Shift+O` | Outline |
| `Ctrl+P` | Print or save as PDF |
| `Ctrl+E` | Open in editor |
| `Ctrl+R` or `F5` | Reload |
| `Ctrl` with `+`, `-`, `0` | Larger, smaller, normal text |
| `Alt+←`, `Alt+→` | Back, forward |
| `j`, `k` | Scroll down, up |
| `d`, `u` | Half a page down, up |
| `gg`, `G` | Top, bottom |
| `Esc` | Close the menu, find bar or outline |

`Ctrl`+click or a middle click on a link to another Markdown file opens it in a new tab.

## Privacy

MarkDuck has no accounts and no telemetry. It makes one network request of its own: once a day it asks GitHub for a new version, and nothing about you or your documents is sent with that. **Update automatically** in the ⋯ menu switches it off. Every document is treated as untrusted: scripts in it are removed, and nothing remote is loaded until you click **Load images**. Then only the pictures of that document are fetched, until you close its tab. A click on a web link opens it in your browser.

MarkDuck stores the names of recent files, reading positions, the text size and your editor on your own computer. **Clear recent files** in the ⋯ menu deletes the first two. [Where these files are](docs/platforms.md#files-on-disk) and [how documents are kept harmless](docs/security.md) is documented.

## Build from source

You need Rust, Node.js 24 and, on Linux, the WebKitGTK 4.1 development files. [Development](docs/development.md) has the package lists for each system.

```sh
npm ci
npm run tauri dev                    # run it
npx tauri build                      # build the packages for your system
```

On Linux, `packaging/install-local.sh` builds MarkDuck and installs it for your user, without a password; `--remove` takes it away again. `npx tauri build` makes only the AppImage. The `.rpm` and `.deb` have [their own script](docs/packaging.md#building-the-packages).

More: [documentation](docs/README.md), [contributing](CONTRIBUTING.md), [changelog](CHANGELOG.md), [what is left to do](TODO.md).

## License

[MIT](LICENSE). The licenses of the libraries inside MarkDuck are in [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt).
