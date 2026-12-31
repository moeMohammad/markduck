# MarkDuck specification

**Status:** draft for v1 · **Date:** 2026-12-31 · **License:** MIT

MarkDuck is a small desktop app for macOS, Linux and Windows that opens a Markdown file quickly and makes it pleasant to read. It is not an editor or a notes app.

**Guiding rule: the document is the interface.** A feature that slows down opening, or distracts from reading, does not go in.

Items marked *(default)* were filled in while writing this spec and have not been discussed. Change them freely.

---

## 1. Scope

### In v1

- Open files by double-click, drag and drop, file dialog or command line
- "Open with MarkDuck" in the file manager's right-click menu
- Tabs
- GitHub-flavored Markdown, highlighted code, math and Mermaid diagrams
- Live reload when the file changes on disk
- Outline, find, print/PDF, open in editor
- Light and dark, following the system
- Remote images blocked until one click

### Never

Editing, accounts, sync, telemetry, plugins, AI features, or a process that stays running after the window closes.

### Not in v1

Custom themes or CSS, a theme switch, folder sidebar, search across files, wiki links, session restore, automatic updates, Flatpak, reading from stdin, MDX.

---

## 2. Interface

### Window

One window with the normal system title bar, which shows the active file name. There is no toolbar.

```
┌─ README.md ─────────────────────── – □ ✕ ┐
│  README.md  ×  │  CHANGELOG.md  ×        │  only with 2 or more tabs
├──────────────────────────────────────────┤
│                                    ☰  ⋯  │  faint, hidden while scrolling down
│                                          │
│          Project title                   │
│          Body text in one                │
│          centered column                 │
│                                          │
└──────────────────────────────────────────┘
```

- **Tab strip:** hidden with a single file, shown from the second tab on.
- **☰ and ⋯:** float at the top right. They fade out on scrolling down and return on scrolling up, moving the mouse to the top, or keyboard focus.
- **Window size and position** are remembered. *(default)*

### Empty screen

The duck, one line ("Drop a Markdown file here"), an **Open** button, and up to 5 recent files. The duck appears here and in the app icon, nowhere else.

### Menu (⋯)

Open · Find · Print · Open in editor · Change editor · Text size − / + · Clear recent files · About

The Linux AppImage adds one more: **Add to file manager** (or **Remove from file manager**). See [Open with MarkDuck](#open-with-markduck).

There is no settings window. On macOS the same commands also appear in the menu bar, as users expect there.

### Tabs

| Action | Result |
|---|---|
| Open a file while MarkDuck is running | New tab, window comes to the front |
| Open a file that already has a tab | Switches to that tab |
| Open several files at once | One tab each, first one active |
| Close the last tab | Window closes and the app quits *(default)* |
| Two tabs with the same file name | Parent folder is added to tell them apart |

Tabs can be reordered by dragging and closed with a middle click. They are not restored on the next launch: MarkDuck always starts clean. *(default)*

### Outline

- A panel on the right, closed by default, listing the headings.
- The current section is marked while scrolling. Clicking a heading jumps to it.
- In a narrow window it overlays the text instead of squeezing it.
- With no headings, ☰ is hidden.

### Find

- A small bar at the top right with a match count, previous, next and close.
- Case-insensitive; matches are highlighted in the text.
- Finds text inside collapsed sections and expands them when a match is reached.
- Ships in the app because the three webviews do not offer the same built-in find.

### Open in editor

On first use, MarkDuck asks the user to pick an application and remembers it. It cannot use the system default, because that may be MarkDuck itself. **Change editor** in the menu picks another one.

### Shortcuts

On macOS, `Ctrl` becomes `Cmd` except for `Ctrl+Tab`, and back/forward are `Cmd+[` and `Cmd+]`.

| Keys | Action |
|---|---|
| `Ctrl+O` | Open |
| `Ctrl+W` | Close tab |
| `Ctrl+Tab` / `Ctrl+Shift+Tab` | Next / previous tab |
| `Ctrl+1` … `Ctrl+9` | Go to tab |
| `Ctrl+F` | Find |
| `Ctrl+Shift+O` | Outline |
| `Ctrl+P` | Print / save as PDF |
| `Ctrl+E` | Open in editor |
| `Ctrl+R` | Reload |
| `Ctrl` with `+` / `-` / `0` | Text size up / down / reset |
| `Alt+←` / `Alt+→` | Back / forward |
| `Esc` | Close find, outline or menu |

Vim-style keys are always on, except while typing in the find bar:

| Keys | Action |
|---|---|
| `j` / `k` | Scroll down / up |
| `d` / `u` | Half a page down / up |
| `gg` / `G` | Top / bottom |
| `/` | Find |
| `n` / `N` | Next / previous match |

---

## 3. Visual design

Very minimal: type, spacing and one accent color. No shadows on content, no gradients, no decorative icons.

- **Fonts:** the system UI font for text and the system monospace font for code. No text fonts are bundled.
- **Text:** 17 px, line height 1.65, column up to 72 characters wide.
- **Headings:** set apart by size, weight and space, without rules beneath them.
- **Links:** text color with an accent underline.
- **Motion:** short fades only, none when the system asks for reduced motion.

Starting palette *(default)*:

| Token | Light | Dark |
|---|---|---|
| Background | `#FDFDFC` | `#161615` |
| Text | `#1F1F1E` | `#E4E4E1` |
| Muted text | `#6B6B68` | `#9A9A95` |
| Border | `#E7E7E4` | `#2C2C2A` |
| Code background | `#F5F5F3` | `#1F1F1D` |
| Accent (duck yellow) | `#B07D00` | `#F2B705` |
| Find highlight | `#FFE08A` | `#6B5200` |

The theme follows the system and changes live. There is no switch.

**Accessibility:** everything works from the keyboard, focus is always visible, body and muted text meet WCAG AA contrast, and the UI uses proper roles and labels for screen readers.

---

## 4. Documents

### Rendering

| Feature | Behavior |
|---|---|
| CommonMark and GitHub extensions | Tables, task lists (read-only), strikethrough, autolinks, footnotes, alerts, emoji codes |
| Frontmatter | Collapsed block above the document |
| Code blocks | Highlighted, with a copy button on hover or focus |
| Math | `$…$`, `$$…$$` and `math` code blocks |
| Mermaid | `mermaid` code blocks, following light/dark. On error, shows the source and a short message |
| Raw HTML | A safe subset, including `<details>`, `<kbd>`, `<sub>`, `<sup>`, `<img>` and `align` |
| Wide tables and code | Scroll inside their own box; the page never scrolls sideways |

### Files

- **Associated types:** `.md`, `.markdown`, `.mdown`, `.mkd`. MarkDuck offers to open them but never makes itself the default. Any other text file can be opened explicitly.
- **Encoding:** UTF-8, or UTF-16 with a byte-order mark. Anything else is decoded as well as possible, with a notice.
- **Large files** *(default)*: above 2 MB, code highlighting is skipped. Above 20 MB, MarkDuck asks before opening.
- **Missing or unreadable files:** the tab explains the problem in one sentence and offers Retry.

### Open with MarkDuck

Right-clicking a Markdown file offers MarkDuck on every system. The exact wording and place belong to the system:

| System | What the user sees | How it gets there |
|---|---|---|
| macOS | **Open With ▸ MarkDuck** | Declared in the app; available once it is in Applications |
| Windows | **Open with MarkDuck**, and MarkDuck in the **Open with** list | Written by the installer, removed by the uninstaller |
| Linux, `.rpm` or `.deb` | MarkDuck in the file manager's **Open With** choices | Installed with the package, removed with it |
| Linux, AppImage | The same | A desktop entry created by **Add to file manager** |

- **Several files:** selecting more than one opens one tab each, in a single window.
- **Windows 11:** the direct entry sits under **Show more options**. Its new top-level menu requires a packaged, signed app extension, which v1 does not have. The ordinary **Open with** list is in the top-level menu.
- **AppImage:** it is one file with no installer, so nothing registers it automatically. The empty screen offers **Add to file manager** once, and the ⋯ menu keeps it available. It writes a desktop entry and icon under `~/.local/share`, only after that click. If the AppImage is moved, the entry is corrected the next time MarkDuck is started from its new place.
- **Default app:** MarkDuck never takes over as the default. Check that Tauri's Windows installer respects this, and override its association step if it does not.

### Live reload

- Changes appear within about 200 ms of saving.
- Only the changed parts of the page are replaced. The top visible block stays where it is, and unchanged diagrams are not redrawn.
- Saves that replace the file (as Vim and many editors do) work the same as direct writes.
- If the file is deleted, the content stays with a small "file no longer exists" notice. If it returns, reloading resumes.
- `Ctrl+R` covers network drives, where change events may not arrive.

### Reading position

The position is remembered for the last 100 files and restored on opening. A link to a specific heading takes priority. *(default: 100)*

### Links

| Link | Result |
|---|---|
| `#heading` | Scrolls there and adds a back step |
| Another Markdown file | Same tab, with back and forward; `Ctrl`+click or middle click opens a new tab |
| `http`, `https`, `mailto` | System browser or mail app |
| Any other local file | Shown in the file manager, never launched |
| Any other scheme | Does nothing |

Hovering over a link shows its real destination at the bottom left.

### Images

- **Local** images load automatically, relative to the document.
- **Remote** images are replaced by a placeholder with their alt text. If there are any, one quiet line at the top says "3 remote images blocked · **Load images**".
- One click loads them for that document until its tab is closed, including after live reloads. The choice is not remembered.

### Print and PDF

Uses the system print dialog, which also saves PDFs. Output is always light, without any app UI, and with collapsed sections expanded. Page breaks avoid splitting code blocks, table rows and images where possible.

### Command line

```
markduck                    empty screen
markduck a.md b.md          one tab each
markduck --version | --help
```

Relative paths are resolved from the caller's folder, even when MarkDuck is already running.

---

## 5. Architecture

**Tauri 2**, with a Rust core and plain TypeScript in the system webview. No UI framework: the interface is a tab strip, a panel, a bar and a menu.

```
double-click / CLI / drop
          │
          ▼
┌───────────── Rust ──────────────┐        ┌────────── Webview ──────────┐
│ app: args, single instance,     │ events │ tabs, outline, find, menu   │
│      windows, state, watcher    ├───────►│ patch document in place     │
│ core: decode → parse →          │        │ KaTeX, Mermaid on demand    │
│       highlight → sanitize      │◄───────┤                             │
└─────────────────────────────────┘commands└─────────────────────────────┘
```

### Layout

```
markduck/
├── crates/markduck-core/   Markdown → safe HTML. No Tauri dependency
├── src-tauri/              desktop app
├── ui/                     TypeScript, CSS, icons
├── fixtures/               sample documents for tests
├── SPEC.md  README.md  LICENSE
```

### Dependencies

Stable versions as of this date. Tauri 3 is still in alpha, so v1 stays on Tauri 2.

| Purpose | Choice | Version |
|---|---|---|
| App shell | `tauri` | 2.13 |
| One running instance | `tauri-plugin-single-instance` | 2.5 |
| File dialog | `tauri-plugin-dialog` | 2.9 |
| Opening links | `tauri-plugin-opener` | 2.7 |
| Window size | `tauri-plugin-window-state` | 2.5 |
| Markdown | `comrak`, without its CLI feature | 1.5 |
| Highlighting | `syntect` through comrak, class-based output | 5.3 |
| More languages (TypeScript, TOML…) | `two-face` | 0.5 |
| HTML sanitizing | `ammonia` | 4.2 |
| File watching | `notify` | 9.0 |
| In-place updates | `idiomorph` | 0.9 |
| Math | `katex` | 0.19 |
| Diagrams | `mermaid` | 13.0 |
| Build | `vite`, `typescript` | 8.4, 7.1 |

Mermaid is by far the heaviest frontend part: about 2.7 MB of script, 0.9 MB compressed. It ships in the app but loads only for documents that contain a diagram, as does KaTeX. No library is ever fetched from the internet.

### Core output

`render(bytes, options)` returns:

- `html`: sanitized, with source positions for restoring scroll
- `outline`: heading level, text and id
- `title`: first heading, if any
- `remote_images`: count
- `has_math`, `has_mermaid`
- `notices`: for example, an encoding fallback

### Commands and events

| Direction | Name | Purpose |
|---|---|---|
| UI → Rust | `ready` | UI is loaded; returns documents waiting to open |
| UI → Rust | `open_dialog`, `open_paths` | Open files |
| UI → Rust | `follow_link` | Rust classifies the link and acts on it |
| UI → Rust | `reload`, `close_tab` | Re-render; stop watching |
| UI → Rust | `load_remote_images` | Re-render one document with remote images |
| UI → Rust | `open_in_editor`, `choose_editor` | Editor |
| UI → Rust | `save_position` | Reading position |
| Rust → UI | `document_opened`, `document_updated`, `document_missing` | Changes to show |

The UI never receives general file, shell or network access.

### Startup

1. Rust reads the arguments and starts rendering the file while a hidden window loads.
2. The UI calls `ready` and receives the finished HTML.
3. The window is shown after the text is in place, in the right theme. Math and diagrams fill in afterwards.
4. If anything stalls for a second, the window is shown anyway.

Files arrive as arguments on Linux and Windows, and as an "opened" event on macOS. The single-instance plugin forwards later launches to the running app. All three routes end in the same function.

### File watching

Watch the parent folder (not its subfolders), filter for the open file, and wait about 100 ms for a burst of events to settle. Tabs in the same folder share a watcher. Skip the update if the content is unchanged.

### Stored data

One JSON file in the platform's app data folder: recent files, reading positions, text size and chosen editor. It is written atomically. If it is damaged, MarkDuck starts with defaults. **Clear recent files** also clears reading positions.

---

## 6. Security and privacy

Every document is treated as untrusted. Opening one must never run code or contact a server.

1. **Sanitize last.** The final HTML, including highlighting, passes through an allowlist. Scripts, event handlers, `style`, forms, frames and embedded objects are removed. Only class names that MarkDuck generates are kept.
2. **Prefix ids** from the document so they cannot collide with the app's own.
3. **Content security policy:** scripts only from the app itself, no `eval`, no outgoing connections, no frames.
4. **Remote images** are removed in Rust, covering `src`, `srcset` and `<source>`. A Mermaid block containing a remote URL stays as source code until images are loaded, because a diagram can also request images.
5. **Local images** are served by a small handler that returns only known image types.
6. **Network paths** (`\\server\share`, `file://server/…`) count as remote and are never followed automatically. On Windows, merely touching one can leak login credentials.
7. **Mermaid** runs with `securityLevel: "strict"`; **KaTeX** with `trust: false`.
8. **Navigation** away from the app page is blocked. All links go through `follow_link`.

MarkDuck makes no network requests of its own, including update checks.

**To verify early:** KaTeX and Mermaid need inline styles, but browsers ignore `'unsafe-inline'` when a nonce is present, and Tauri may add one to `style-src`. If so, turn off Tauri's CSP modification for `style-src` only, never for `script-src`.

---

## 7. Lightweight targets

These are goals to measure, not results. Record real numbers in milestone 1 and adjust if needed.

| Measure | Target |
|---|---|
| Launch to readable text, app not running | under 500 ms |
| Open another file, app already running | under 150 ms |
| Render a 100 KB document in the core | under 30 ms |
| `.exe`, `.rpm` and `.deb` | under 15 MB each |
| `.dmg` (both Mac processor types) | under 25 MB |
| AppImage | measure, then set a limit |
| CPU while idle | effectively 0% |
| Memory | measure, then set a limit |

- Setting `MARKDUCK_TIMING=1` prints the time of each startup step.
- The AppImage will be much larger than the others because it carries its own copy of WebKitGTK. It also has to be mounted on launch, so measure its startup separately from a plain build.
- Any new dependency needs a reason, and its size is checked.

---

## 8. Platforms and releases

Every version is published on **GitHub Releases**:

| System | Webview | Download |
|---|---|---|
| macOS, Apple silicon and Intel | WKWebView | `MarkDuck_<version>_universal.dmg` |
| Fedora, openSUSE and similar, x86-64 | WebKitGTK 4.1 from the system | `MarkDuck_<version>_x86_64.rpm` |
| Debian, Ubuntu, Mint and similar, x86-64 | WebKitGTK 4.1 from the system | `MarkDuck_<version>_amd64.deb` |
| Any other Linux, x86-64 | WebKitGTK 4.1, bundled | `MarkDuck_<version>_x86_64.AppImage` |
| Windows 10 and 11, x86-64 | WebView2 | `MarkDuck_<version>_x64-setup.exe` |

A `SHA256SUMS` file is included so downloads can be checked. ARM builds for Linux and Windows are not in v1.

### Release process

1. Update the version and changelog, then push a tag such as `v1.0.0`.
2. GitHub Actions runs the tests on all three systems. Any failure stops the release.
3. Each system builds its own packages; the Linux job builds all three formats.
4. The packages and checksums are attached to a **draft** release.
5. After the manual checks in section 9, the draft is published by hand.

Ordinary pushes and pull requests run the tests but publish nothing.

### Notes

- **macOS:** one `.dmg` serves both processor types. It gets a free ad-hoc signature, which Apple silicon requires to run an app at all.
- **Windows:** the installer works per user, without administrator rights.
- **Linux:** the README recommends the `.rpm` or `.deb` first, since they are small and use the system's web engine, and the AppImage for everything else.
  - All three are built on the oldest supported Ubuntu runner that has WebKitGTK 4.1, so they also run on older distributions.
  - Check that the `.rpm` names its dependencies correctly for both Fedora and openSUSE, whose package names differ.
  - Test the AppImage on current Fedora, since bundled WebKitGTK can clash with newer graphics drivers.
- **Security warnings:** v1 has no paid certificates, so macOS and Windows will warn on first launch. The README shows how to proceed. Signing can come later if people use the app.
- **Updates:** manual downloads from GitHub Releases.
- **Development:** Fedora is the main platform. Building needs `webkit2gtk4.1-devel`.

---

## 9. Testing

- **Core:** CommonMark and GitHub examples, plus snapshot tests of `fixtures/`.
- **Security:** a set of hostile documents (scripts, event handlers, `javascript:` links, remote images in every form, network paths). A test confirms that opening each one causes no network request.
- **Files:** direct save, replace-on-save, delete and restore, rename, rapid saves.
- **UI:** scripted tests of tabs, links, find and shortcuts against the built frontend.
- **Linux packages:** install, launch and remove the `.rpm` on Fedora and openSUSE and the `.deb` on Debian and Ubuntu; run the AppImage on Arch.
- **By hand, on each system before a release:** double-click to open, "Open with MarkDuck" with one and several files, second launch, drag and drop, theme change, print to PDF, screen reader basics, and Wayland with an NVIDIA GPU, a known trouble spot for WebKitGTK.

---

## 10. Milestones

**1. It opens a file.** Core rendering with sanitizing, a window, light and dark, `markduck file.md`, startup timing.
*Done when* a real README looks good on Fedora, the hostile documents are harmless, and startup has been measured.

**2. It is a good reader.** Live reload, links with back/forward, image blocking, outline, find, shortcuts, reading position.
*Done when* it can replace the VS Code preview for daily use.

**3. It is a proper app.** Tabs, single instance, empty screen, recent files, menu, editor, math, Mermaid, print.
*Done when* everything in section 1 works on Linux.

**4. It ships.** macOS and Windows fixes, "Open with MarkDuck", icon, README, and automated GitHub Releases with `.dmg`, `.exe`, `.rpm`, `.deb` and `.AppImage`.
*Done when* all three systems pass the checks in section 9 and v1.0.0 is published.

---

## 11. Open items

- Check that the name "MarkDuck" is free on GitHub and the package registries before publishing.
- Draw the duck: app icon and empty screen.
- Choose highlighting colors that fit the palette in both themes.
- Find someone with a Mac and a Windows machine, or virtual machines, for milestone 4.
