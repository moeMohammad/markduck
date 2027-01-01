@AGENTS.md

## Claude Code

- `npx playwright test` and the first `cargo build --profile fast` take minutes on a cold cache. Run them in the background and go on.
- To look at a change of the interface, run the end-to-end tests and read the screenshots in `e2e/out/`, instead of starting the app on the user's desktop.
- After a change to the app, finish with `packaging/install-local.sh`, as described in *Install after every change* above. It takes about a minute; run it only after the checks have passed.
- `docs/` is not loaded by itself. Open the page that the table above names before you edit.
