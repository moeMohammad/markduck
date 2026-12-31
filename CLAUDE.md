@AGENTS.md

## Claude Code

- `npx playwright test` and the first `cargo build --profile fast` take minutes on a cold cache. Run them in the background and go on.
- To look at a change of the interface, run the end-to-end tests and read the screenshots in `e2e/out/`, instead of starting the app on the user's desktop.
- `docs/` is not loaded by itself. Open the page that the table above names before you edit.
