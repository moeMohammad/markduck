# Troubleshooting

## Installing

**macOS says the app cannot be verified, or is damaged.** It is not signed with a paid certificate. The [README](../README.md#macos) shows how to open it.

**Windows says "Windows protected your PC".** The same reason: [README](../README.md#windows).

**The `.rpm` or `.deb` cannot be installed because of missing dependencies.** The distribution is too old: MarkDuck needs WebKitGTK 4.1 from version 2.40, and glibc 2.35. The AppImage brings WebKitGTK but needs the same glibc.

**The AppImage does not start and mentions FUSE.** Install FUSE from your distribution, or start it without:

```sh
APPIMAGE_EXTRACT_AND_RUN=1 ./MarkDuck_1.0.0_x86_64.AppImage
```

**The AppImage does nothing on double-click.** Make it executable: `chmod +x MarkDuck_*.AppImage`.

## "Open with MarkDuck" is missing

- **macOS:** MarkDuck has to be in Applications, and opened once.
- **Windows 11:** look under **Show more options**, or in **Open with**.
- **AppImage:** choose **Add to file manager** in the ⋯ menu. If the file was moved, start it once from its new place.

## The window is empty or flickers (Linux)

This is usually the graphics driver and WebKitGTK. Try the variables in [web-engines.md](web-engines.md#linux-graphics), and report which one helps. With the AppImage, also try the `.rpm` or `.deb`, which use the web engine of your system.

## A file does not reload

- **On a network drive** the system may not report changes. Press `Ctrl+R`.
- **On Linux**, there is a limit on watched folders, which editors and sync programs share. If it is reached, a notice above the document says that changes will not appear by themselves. To raise it:

  ```sh
  echo fs.inotify.max_user_watches=524288 | sudo tee /etc/sysctl.d/90-inotify.conf
  sudo sysctl --system
  ```

## Something in the document is missing

- **Pictures from the web** are blocked until you click **Load images**.
- **A local picture** has to exist at the path in the document, relative to the document, and be a common picture format under 100 MB.
- **Pictures on another computer** (`\\server\…`) are never loaded, except when the document itself is on that share.
- **Styles, scripts, forms and embedded pages** are removed. This is [on purpose](security.md).
- **Code without colours, or a diagram shown as source:** see the [limits](product.md#limits).
- **Wrong characters:** save the file as UTF-8.
- **`$` signs turned into a formula:** write `\$`.

## "Open in editor" starts the wrong application

Choose **Change editor** in the ⋯ menu. On Linux you pick a `.desktop` entry, usually in `/usr/share/applications`; Flatpak keeps its own in `/var/lib/flatpak/exports/share/applications`.

## Start from scratch

Close MarkDuck and delete its [files](platforms.md#files-on-disk).

## Reporting a bug

Open an [issue](https://github.com/moeMohammad/markduck/issues) with the version from **About**, your system, which package you installed, and a small document that shows the problem. On Linux, add what MarkDuck prints when it is started from a terminal, and whether you use Wayland or X11. Report security problems [privately](../SECURITY.md).
