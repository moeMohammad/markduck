# Platforms

How MarkDuck fits into each system, and what is different there. Differences between the web engines are in [web-engines.md](web-engines.md), the packages in [packaging.md](packaging.md), and what has been tested where in [testing.md](testing.md#platforms).

## At a glance

| | macOS | Windows | Linux |
|---|---|---|---|
| Versions | 13 or later | 10 and 11 | glibc 2.35 or later |
| Processors | Apple silicon and Intel | x86-64 | x86-64 |
| Files arrive as | "Opened" events | Arguments | Arguments |
| Second launch | The system sends the files to the running app | `tauri-plugin-single-instance` | D-Bus |
| Menu | ⋯ and the menu bar | ⋯ | ⋯ |
| "Open in editor" picks | An app in Applications | An `.exe` | A `.desktop` entry, or a program |
| Command in the terminal | Not on the `PATH` | Not on the `PATH` | `markduck`, with `.rpm` and `.deb` |

## Files on disk

MarkDuck stores one file of its own, `state.json`: recent files, reading positions, text size, editor and when it last looked for updates. A second one, `.window-state.json`, holds the size and position of the window. The identifier of the app, `io.github.moemohammad.markduck`, is written as `<id>` here:

| System | `state.json` | `.window-state.json` |
|---|---|---|
| Linux | `~/.local/share/<id>/` | `~/.config/<id>/` |
| macOS | `~/Library/Application Support/<id>/` | the same folder |
| Windows | `%APPDATA%\<id>\` | the same folder |

The web engine keeps its own folder, without anything about your documents: `~/.cache/<id>` on Linux, `%LOCALAPPDATA%\<id>` on Windows.

All of this can be deleted while MarkDuck is closed. On Linux, `XDG_DATA_HOME`, `XDG_CONFIG_HOME` and `XDG_CACHE_HOME` are respected. Removing a Linux package or the macOS app leaves these files; the Windows uninstaller has a checkbox for them.

## The default application

MarkDuck offers itself for Markdown and never writes a setting that makes it the default. The system can still pick it when there is no better candidate:

- **Linux:** if no default is set and the other applications only claim plain text, desktops choose the one that claims `text/markdown`. openSUSE picks a default for every type by itself.
- **macOS:** `.mdown` and `.mkd` go to MarkDuck if no other app claims them. `.md` and `.markdown` stay with TextEdit or Xcode.
- **Windows:** without a default, a double click asks which application to use.

## Linux

- **One running instance.** `forward.rs` asks over D-Bus whether MarkDuck is running, before GTK is loaded. The second launch is then over almost at once. It passes on the activation token of Wayland, without which the window could not come to the front.
- **Updates** replace the AppImage, or the program in `~/.local/bin`, by themselves. The `.rpm` and `.deb` need your password: [updates.md](updates.md).
- **App id.** The program name, the desktop file and `StartupWMClass` are all `markduck`. If they differ, KDE shows no icon.
- **File watching** uses inotify, which has a limit on watched folders. When it is reached, live reload stops for that folder; see [troubleshooting](troubleshooting.md#a-file-does-not-reload).
- **Editors in a terminal.** Desktop entries with `Terminal=true` are started in the first terminal that is found from a list in `editor.rs`.
- **AppImage.** It needs no installation, so the system learns about it only through **Add to file manager**, which writes a desktop entry and an icon under `~/.local/share`. If the file is moved, the entry is corrected the next time it is started. Its variables are removed from the environment of programs that MarkDuck starts, or an editor would load the wrong libraries (`children.rs`).

## macOS

- A file can arrive before the app has finished starting. `app.rs` copes with both orders.
- The menu bar has the same commands as ⋯, because people look there. Its items are never greyed out; a command without a document does nothing.
- The open dialog has no file type filter, so any text file can be picked.
- Closing the window quits the app, which is unusual on macOS but follows from having one window and no background process.

## Windows

- Explorer starts one process for each selected file. The first becomes the app, the others hand over their file and end. Windows offers the entry for up to 100 files.
- **Open with MarkDuck** is under **Show more options** in Windows 11. The upper level of the new menu is open only to signed, packaged apps.
- Touching a network path can send the user's login to the server behind it, so such paths in documents are never touched. Opening a document that lies on a network share works, and pictures from the same share are shown.
- The first start is slow, because WebView2 sets up its folder. On GitHub's runners it took 5 to 12 s, later starts about 0.5 s.
