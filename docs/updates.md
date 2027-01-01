# Updates

MarkDuck looks for a newer release by itself and installs it. Reading is never interrupted for that: no dialog, no message, only a dot on ⋯ and an entry at the top of the menu. **Update automatically** in the same menu switches it off.

## What happens

1. Three seconds after the text is on screen, at most once a day, MarkDuck fetches `latest.json` from the [latest release](https://github.com/moeMohammad/markduck/releases/latest). A window that stays open looks again after a day. Without a network, the next start or the next hour tries again.
2. If the version there is higher, it goes on in one of three ways:

| Installed with | Way | The menu says |
|---|---|---|
| macOS app, in a folder that you may write to | Downloads and replaces it at once. The next start is the new version | **Restart to use version …** |
| AppImage, or `packaging/install-local.sh` | The same | **Restart to use version …** |
| Windows installer | Downloads, and installs when MarkDuck quits | **Restart to use version …** |
| `.rpm` or `.deb`, or a macOS app that you may not write to | Only tells, since the system asks for the password of an administrator. A click downloads and installs it | **Install version …**, then **Restart to use version …** |

A restart opens the same files again, each where you were reading.

A copy that MarkDuck did not package itself is left alone and has no such menu entry: one built from source, started from the macOS disk image, packaged by a distribution, or an AppImage in a folder that you may not write to.

The AppImage keeps its file name, even if that contains an old version number.

## Why it can be trusted

- **Every download is signed.** The public key is in `src-tauri/tauri.conf.json` and so in every installed copy; the private one signs the packages during the release. A file with a wrong signature is thrown away. Someone who takes over the release page or the connection cannot install anything.
- **The signature contains the version** (`requireSignedVersion`). An old release with a known hole cannot be passed off as a new one, and MarkDuck never goes back to a lower version.
- **The page has no part in it.** It may say "install what you found" and "restart", nothing else. Address and key cannot be changed from there.
- The request contains nothing about you or your documents. Like every web server, GitHub sees your IP address and when you asked.

## How it is built

`src-tauri/src/updates.rs` does the work. `tauri-plugin-updater` fetches, compares and verifies, and installs on macOS and Windows. Its own commands are not open to the page.

On Linux, MarkDuck installs by itself, because the plugin knows neither a plain program nor packages made by nfpm. It recognises its installation by a file that our packages and `install-local.sh` put at `<prefix>/share/markduck/package`, with one word in it: `rpm`, `deb` or `binary`. Packages are installed with `pkexec`, which shows the password dialog of the desktop. An AppImage is recognised by running from inside its own image, because the variable `APPIMAGE` alone is also inherited from other AppImages.

`latest.json` is written by `packaging/updates.mjs`, which also signs the files and checks each signature against the public key:

| Entry | File |
|---|---|
| `darwin-universal` | `MarkDuck_<version>_universal.app.tar.gz` |
| `windows-x86_64` | `MarkDuck_<version>_x64-setup.exe` |
| `linux-x86_64-appimage` | `MarkDuck_<version>_x86_64.AppImage` |
| `linux-x86_64-binary` | `MarkDuck_<version>_x86_64.tar.gz` |
| `linux-x86_64-rpm` | `MarkDuck_<version>_x86_64.rpm` |
| `linux-x86_64-deb` | `MarkDuck_<version>_amd64.deb` |

**These names, the address of `latest.json` and the public key are part of every installed copy.** Change one of them, and installed copies cannot update any more.

## The key

The private key and its password are secrets of the GitHub repository, `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. GitHub does not show them again, so whoever maintains MarkDuck needs a copy of their own in a safe place.

**If the key is lost**, installed copies can never be updated from within again; everyone has to install a version with a new key by hand. **If it is stolen**, remove the secrets, and publish a version with a new public key, signed with the old key.

## Testing

[testing.md](testing.md#updates) describes a test that lets an old version update itself, on all three systems. To see what happens on your computer, start `markduck` in a terminal: errors are printed there.
