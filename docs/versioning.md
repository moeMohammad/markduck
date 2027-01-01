# Versions and dependencies

## What a version number means

MarkDuck follows [Semantic Versioning](https://semver.org). It has no API, so the numbers speak about what users and their files experience:

| Part | Raised when | Examples |
|---|---|---|
| Major | Something people rely on goes away or works differently | A command-line option removed, an older system no longer supported, a stored file that an older version cannot read |
| Minor | Something new, compatible with before | A new feature, a new file extension |
| Patch | Fixes only | A wrong rendering, a security update of a library |

`markduck-core` and the commands between Rust and the page are internal. Changes there do not count.

`state.json` stays readable in both directions: new fields have defaults, and unknown ones are ignored.

Installed copies [update](updates.md) to every version that is published as the latest, major ones included.

## One source of the version

The version is written in the root `Cargo.toml`. `tauri.conf.json` must not name one, so that Tauri takes it from there. The copies in `Cargo.lock`, `package.json`, `package-lock.json` and the AppStream file are kept in step by a script:

```sh
node packaging/set-version.mjs 1.2.0      # write it everywhere
node packaging/set-version.mjs --check    # CI runs this
node packaging/set-version.mjs --print
```

The download names in `README.md` also contain the version. They are changed by hand; see [releasing.md](releasing.md).

## Dependency policy

- **A new dependency needs a reason**, written in the commit or next to it in `Cargo.toml`. Prefer a few lines of our own to a library for a small task. No UI framework.
- Check what it adds to the size of the package, against the [budgets](performance.md#targets-and-measurements).
- Stable versions only.
- `Cargo.lock` and `package-lock.json` are committed. CI and releases use exactly what they say.
- Everything ships inside the app. Nothing is loaded from the internet at run time, apart from [updates](updates.md) of the whole app.
- After any change: `node packaging/notices.mjs`.

There is no bot for updates. Look for them by hand, before a release at the latest:

```sh
npm outdated
npm audit
cargo update --dry-run --verbose
```

Security updates of the libraries that read documents come first: ammonia, comrak, syntect, KaTeX and Mermaid.

After updating:

- **comrak, syntect, two-face or ammonia:** the snapshots show what changed in the output. Read the difference before accepting it.
- **Mermaid or KaTeX:** the hostile documents in the UI tests matter most, and `ui/src/mermaid.ts` relies on Mermaid's configuration. Mermaid is therefore fixed to its minor version.
- **TypeScript and Vite** are fixed to their minor versions too, since theirs can contain breaking changes.

## Tauri

Tauri has two halves: the Rust crates (`tauri`, `tauri-build`, the plugins) and the npm packages (`@tauri-apps/api`, `@tauri-apps/cli`). **`tauri` and both npm packages must have the same minor version.** `tauri build` stops when they differ.

`package.json` fixes the minor version, but `tauri = "2.13"` in `Cargo.toml` also accepts 2.14. So a plain `cargo update` can move one half without the other. To upgrade:

1. Read the release notes of Tauri, and of `wry` and `tao`, which do the work on each platform.
2. Raise `tauri` in `src-tauri/Cargo.toml` and `@tauri-apps/*` in `package.json`, then run `cargo update` and `npm install`.
3. `npx tauri info` shows the versions side by side.
4. Run the tests, then a [dry run of the release](releasing.md#dry-run), because most of what Tauri does differs by platform.

The plugins have minor versions of their own. Their npm packages are not installed: the page never talks to a plugin, only Rust does.

`gtk` in `src-tauri/Cargo.toml` must be the version that Tauri uses, or two copies end up in the build.

**Tauri 3** is in alpha. MarkDuck stays on Tauri 2 until 3 is stable. The move is then a project of its own: the Linux side changes to a newer GTK, which affects the AppImage, the package dependencies, printing and the clipboard.

## Web engines

MarkDuck does not choose these; the system does. Raising a minimum version (see [web-engines.md](web-engines.md)) means changing `src-tauri/tauri.macos.conf.json`, `packaging/nfpm.yaml` or the build target in `vite.config.ts`, and the table in the README.

The WebKitGTK inside the AppImage is whatever Ubuntu 22.04 offers on the day of the build. Standard support for Ubuntu 22.04 ends in April 2027. After that the Linux job in `release.yml` has to move to 24.04, which raises the needed glibc from 2.35 to 2.39.

## Tools

Rust: the current stable version. CI installs the newest one, so a new Clippy lint can turn CI red without a change of ours. Node.js: 24. GitHub Actions are pinned to major versions, nfpm to an exact version with a checksum.
