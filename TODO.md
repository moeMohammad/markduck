# What is left to do

## Never tried by hand

The app was developed on Fedora 45 with KDE, Wayland and an NVIDIA card. On macOS and Windows, only GitHub's runners have installed and started the packages; nobody has used MarkDuck there. The full list of manual checks is in [testing.md](docs/testing.md#by-hand).

### macOS

- [ ] The whole list of manual checks, on Apple silicon
- [ ] The same on an Intel Mac
- [ ] The way past the warning for unsigned apps, as the README describes it
- [ ] macOS 13, the oldest version we claim
- [ ] Menu bar and keyboard shortcuts, also with a keyboard that is not US English
- [ ] "Open in editor" with a chosen `.app`

### Windows

- [ ] The whole list of manual checks, on Windows 11
- [ ] The same on Windows 10
- [ ] SmartScreen, as the README describes it
- [ ] The entry in Explorer's right-click menu with one file and with many
- [ ] Installing without WebView2 on the computer
- [ ] High contrast mode, and scaling of 125 and 150 %
- [ ] A document on a network share, with pictures next to it

### Linux

- [ ] GNOME, both Wayland and X11: icon, window coming to the front, "Open With", file dialog
- [ ] A real openSUSE, Debian, Ubuntu and Arch desktop; the package tests use containers without a GPU
- [ ] The AppImage on a real desktop: start, **Add to file manager**, NVIDIA
- [ ] AMD and Intel graphics

### Everywhere

- [ ] An update on a real desktop: macOS, where the system may object to an app that replaces itself, Windows, and the password dialog for `.rpm` and `.deb`
- [ ] Printing on paper
- [ ] A screen reader: Orca, VoiceOver, Narrator
- [ ] Files on network drives, including `Ctrl+R`
- [ ] Startup time on real macOS and Windows computers. GitHub's Macs miss the target by far; see [performance.md](docs/performance.md)

## Project

- [ ] Drive the page on macOS and Windows in tests, not only start the app
- [ ] Move the Linux build off Ubuntu 22.04, whose standard support ends in April 2027. This raises the needed glibc; see [versioning.md](docs/versioning.md#web-engines)
- [ ] Release a new AppImage when WebKitGTK gets security fixes, as it carries its own copy. There is no reminder for this yet
- [ ] Tauri 3, once it is stable

## Signing

macOS and Windows warn before the first start, because the packages have no paid certificate. Worth doing if people use the app:

- [ ] Apple Developer ID and notarisation
- [ ] A certificate for Windows
- [ ] Signatures for `.rpm`, or a package repository

## Known limits

Things that work as built, but could be better.

- An update is always the whole package. For the AppImage that is about 85 MB.
- The interface is in English only.
- On Windows, a page that dies is not loaded again by itself; WebView2 shows its own error page.
- The print dialog's preview and result depend on the web engine. Page breaks are requests that it may ignore.
- An AppImage whose path contains a line break cannot be added to the file manager.
- In Windows 11 the right-click entry is under **Show more options**. The upper level needs a signed, packaged app.
- On macOS, menu items without a use at the moment are not grey.
- MarkDuck can become the default for Markdown without asking for it, where no other app claims the type. [platforms.md](docs/platforms.md#the-default-application) explains when.
- A document can show every local picture that the user may read.

More on limits of [security](docs/security.md#known-limits) and of [large documents](docs/product.md#limits).

## Ideas

Not promised. Each has to fit the [principles](docs/product.md#principles).

- Themes or custom CSS; a switch between light and dark
- A folder sidebar; search across files
- Wiki links
- Reopening the tabs of the last session
- Flatpak
- Reading from standard input
- MDX
- ARM builds for Linux and Windows

## The name

Other small projects called markduck exist on GitHub, and the npm package `markduck` (0.0.1) belongs to someone else. MarkDuck is not published on npm, so this does no harm. The name is free on crates.io.
