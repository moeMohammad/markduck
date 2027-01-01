# Changelog

All notable changes to MarkDuck. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org).

## [Unreleased]

## [1.1.0] - 2027-01-01

### Added

- **MarkDuck keeps itself up to date.** Once a day it looks for a new version and installs it quietly. When one is there, ⋯ shows a small dot, and the menu offers to restart with the same files open. With the `.rpm` and `.deb`, choose **Install version …** there; the system asks for your password.
- Every update is checked against a signature before it is installed.
- **Update automatically** in the ⋯ menu switches this off. MarkDuck then contacts no server on its own, as before.
- On Linux, `packaging/install-local.sh` builds MarkDuck from source and installs it for your user, without a password.

### Good to know

- Version 1.0.0 cannot update itself. Install this version over it once.

## [1.0.0] - 2027-01-01

The first version. MarkDuck opens Markdown files quickly and shows them in a quiet window that is pleasant to read, on macOS, Windows and Linux.

### Added

- **GitHub-flavored Markdown:** tables, task lists, footnotes, alerts, emoji codes and frontmatter, highlighted code with a copy button, math and Mermaid diagrams.
- **Live reload:** a saved change appears at once, and the text you are reading stays where it is.
- **Tabs:** several files share one window. Files that you open later join it.
- **Links between documents**, with back and forward.
- **Outline and find.** Find also looks inside collapsed sections.
- **Reading position:** a document opens where you stopped reading.
- **Remote images are blocked** until you click **Load images**. Scripts in documents never run, and MarkDuck contacts no server on its own.
- **Print and save as PDF**, always in light colours.
- **Open in editor**, with the application you choose.
- **Light and dark**, following the system, and an adjustable text size.
- **Keyboard shortcuts** for everything, including `j`, `k`, `gg`, `G` and `/`.
- **"Open with MarkDuck"** in the file manager. MarkDuck does not make itself the default application.
- **Packages:** `.dmg` for Apple silicon and Intel, an installer for Windows, `.rpm`, `.deb` and AppImage for Linux.

### Good to know

- The macOS and Windows downloads are not signed, so the system warns before the first start. The [README](https://github.com/moeMohammad/markduck#install) shows how to continue.
- MarkDuck was developed and tested on Fedora. On macOS and Windows, automatic tests install and start it, but no one has used it there by hand yet. Please [report](https://github.com/moeMohammad/markduck/issues) what does not work.
- MarkDuck does not update itself. New versions appear on the releases page.

[Unreleased]: https://github.com/moeMohammad/markduck/compare/v1.1.0...HEAD
[1.1.0]: https://github.com/moeMohammad/markduck/releases/tag/v1.1.0
[1.0.0]: https://github.com/moeMohammad/markduck/releases/tag/v1.0.0
