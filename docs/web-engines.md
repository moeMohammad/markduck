# Web engines

MarkDuck does not bring a browser. The page runs in the web engine of the system, which differs by platform and by version.

| System | Engine | Where it comes from | Minimum |
|---|---|---|---|
| Linux, `.rpm` and `.deb` | WebKitGTK, API version 4.1 | The distribution | 2.40, because of functions that Tauri's `wry` calls |
| Linux, AppImage | WebKitGTK 4.1 | Inside the AppImage, from Ubuntu 22.04 | |
| macOS | WKWebView | The system | macOS 13 |
| Windows | WebView2 (Chromium) | Updated by Microsoft; the installer fetches it if missing | |

The minimum versions follow from what the code uses. **Nobody has tested them.** These versions have run the app:

| Version | Where |
|---|---|
| WebKitGTK 2.54.5 | Fedora 45, daily development with Wayland and NVIDIA |
| WebKitGTK 2.52.6 | CI |
| WebKitGTK 2.50.4 | The AppImage, taken from Ubuntu 22.04 |
| The current one in each distribution | Package tests, listed in [testing.md](testing.md#platforms) |
| Those of macOS 26 and Windows Server 2025 | GitHub's runners |

`vite.config.ts` builds the page for ES2022 and Safari 16.

## Differences the code handles

| Difference | What we do | Where |
|---|---|---|
| WebKit has no scroll anchoring | Keep the text still ourselves, and switch the browser's off so that both do not work at once | `scroll.ts`, `app.css` |
| WebKit cuts fractions off `scrollTop` | Round positions to whole pixels ourselves | `scroll.ts` |
| `requestAnimationFrame` may never run in a hidden window | Nothing before `painted` waits for it | `main.ts`, `dom.ts` |
| Older engines lack the Custom Highlight API | Draw the matches of Find as an overlay | `find.ts` |
| `afterprint` comes too early, or not at all | Go back to the normal page after the next input | `print.ts` |
| When GTK's print dialog opens during a key press, the page misses the next key press after it closes | Wait 30 ms before opening it | `ipc.rs` |
| On macOS a shortcut arrives from the menu bar and from the page | Ignore the same command within 120 ms | `commands.ts` |
| `AltGr` counts as `Ctrl`+`Alt` on Windows | Do not treat it as a shortcut | `keys.ts` |
| Engines have their own shortcuts, such as opening downloads | Switch them off, and swallow the rest | `window.rs`, `keys.ts` |
| A middle click starts automatic scrolling | Prevent it on links and tabs | `links.ts`, `tabs.ts` |
| Some systems draw `↩` or the marker of `<summary>` as a colourful emoji | Ask for the text form, and draw the marker with CSS | `html.rs`, `prose.css` |
| The address of the page and of local images differs on Windows | `http://tauri.localhost` and `http://mdimg.localhost` there; `tauri://` and `mdimg://` elsewhere | `window.rs`, `images.rs` |
| Shift+Tab arrives as an unidentified key on X11 | Look at `code` as well | `keys.ts` |
| A hidden window starts tiny and then grows, which moves the scroll position | Do not take that for the reader scrolling | `scroll.ts` |
| Dashed borders are slow to draw in WebKitGTK, about 70 ms in one README | Placeholders have a solid hairline | `prose.css` |
| WebKitGTK misplaces the bullets of lists that mix writing directions | Set the direction on the list, not on each item | `direction.ts` |
| Engines resolve `../` in addresses before we see them | Encode the slashes | `images.rs` |
| Engines flatten elements nested deeper than about 512 | Stop at 100 ourselves | `html.rs` |
| The page cannot always write to the clipboard | Copy in Rust: GTK on Linux, `arboard` elsewhere | `ipc.rs` |
| Rust receives dropped files, so the page gets no drag events | Tabs are reordered with pointer events | `tabs.ts` |

When you find another one, handle it where it occurs, with a comment that names the engine, and add it here.

## Testing in each

| Engine | How |
|---|---|
| WebKitGTK | The [end-to-end tests](testing.md#the-real-app) drive the real app |
| WebKit in general | Playwright's `webkit` project. It is close to WebKitGTK and WKWebView, but it is neither |
| Chromium, near to WebView2 | Playwright's `chromium` project |
| WKWebView, WebView2 | The release workflow starts the installed app and takes screenshots. Nothing drives the page there |

## Debugging

`npm run tauri dev` makes a debug build with developer tools. `Shift` with a right click opens the engine's own menu with **Inspect**, because a plain right click opens MarkDuck's. Release builds have no developer tools.

The page alone, without the app, is easiest to look at with Playwright: `npx playwright test --project=chromium --headed`, with the variables from [testing.md](testing.md#the-page).

## Linux graphics

MarkDuck sets no workarounds for graphics drivers. On the development machine (NVIDIA RTX 5070, KDE on Wayland, WebKitGTK 2.54.5) none are needed, but NVIDIA with Wayland is a known trouble spot for WebKitGTK. If the window stays empty or flickers, these variables narrow it down:

```sh
WEBKIT_DISABLE_DMABUF_RENDERER=1 markduck file.md
WEBKIT_DISABLE_COMPOSITING_MODE=1 markduck file.md
GDK_BACKEND=x11 markduck file.md
```

They belong to WebKitGTK and GTK, and may disappear in a newer version.

**AppImage.** It brings WebKitGTK and GTK, and takes the graphics driver, fonts and X11 libraries from the system. An old WebKitGTK next to a new driver can clash, so the release workflow tests it on current Fedora and Arch, though only with software rendering. Its start script fixes the GTK theme; `window.rs` undoes this, so that light and dark follow the system.
