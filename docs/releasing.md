# Releasing

A tag builds and tests everything and creates a **draft** release. A person checks the draft and publishes it.

## Dry run

The same workflow without a tag builds and tests all packages, and publishes nothing:

```sh
gh workflow run release.yml                        # everything
gh workflow run release.yml -f skip_tests=true     # straight to the packages
gh run watch
```

The packages are attached to the run as the artifact `release`, screenshots from the tests as `test-…`. Do this before every release and after changes to packaging, Tauri or anything specific to one platform.

## Steps

1. **Update** what needs it: [versioning.md](versioning.md#dependency-policy).
2. **Set the version:** `node packaging/set-version.mjs 1.2.0`.
3. **Changelog.** In `CHANGELOG.md`, put `## [1.2.0] - 2027-02-01` below an empty `## [Unreleased]`, so that the notes now belong to the version. Update the links at the end of the file:

   ```
   [Unreleased]: https://github.com/moeMohammad/markduck/compare/v1.2.0...HEAD
   [1.2.0]: https://github.com/moeMohammad/markduck/releases/tag/v1.2.0
   ```

   `node packaging/release-notes.mjs 1.2.0` prints what will be the text of the release.
4. **README.** Replace the version in the download table and in the commands.
5. **Notices:** `node packaging/notices.mjs --check`.
6. **Commit and push**, and wait until CI is green.
7. **Dry run**, if there was none for this state. If updates, installers or Tauri have changed, also `gh workflow run updates.yml`, which lets an older version [update itself](testing.md#updates) on each system.
8. **Tag:**

   ```sh
   git tag v1.2.0
   git push origin v1.2.0
   ```

9. **Check the draft by hand.** Get the packages with `gh release download v1.2.0 --dir /tmp/release`, verify `SHA256SUMS`, and go through the [manual checks](testing.md#by-hand) on each system you have. Write down in [TODO.md](../TODO.md) what could not be checked.
10. **Publish:** `gh release edit v1.2.0 --draft=false --latest`. From then on the README's links lead to it, and **installed copies begin to install it**.
11. **Watch an update.** Start an older copy and see that the ⋯ menu offers the new version within a few seconds. If it has looked within the last day, switch **Update automatically** off and on.

For a version such as `1.2.0-beta.1`, publish with `--prerelease` in place of `--latest`. Installed copies then do not see it.

## What the workflow does

`.github/workflows/release.yml`:

| Job | Task | Stops the release when |
|---|---|---|
| `version` | Compares the copies of the version with each other and with the tag; takes the notes from the changelog | They differ, or there are no notes |
| `tests` | Runs all of CI | Any test fails |
| `linux`, `macos`, `windows` | Build the packages | |
| `test-linux`, `test-macos`, `test-windows` | Install, start and remove the packages: [testing.md](testing.md#the-packages) | A package does not work |
| `draft` | Checks names and sizes, [signs](updates.md#how-it-is-built) the files and writes `latest.json` and `SHA256SUMS`, creates the draft | A file is missing or too big, or the key does not fit the one in the app |

Without a tag, `draft` stops before the last step and only attaches the files to the run. Only this job may write to the repository, and only it gets the private key, when there is a tag. Dry runs sign with a key that is thrown away.

`SHA256SUMS` is made from the very files that were tested.

## When something goes wrong

**The workflow failed, or the draft is bad.** Nobody has seen anything yet, so the tag can be used again:

```sh
gh release delete v1.2.0 --yes          # only if a draft exists
git push origin --delete v1.2.0
git tag --delete v1.2.0
```

Fix, commit, and tag again.

**A published version is broken.** Never replace files or move the tag of a published version, because people have already compared checksums. Release a fixed 1.2.1. Until it is ready, take the bad one out of sight:

```sh
gh release edit v1.2.0 --draft          # hides it; "latest" goes back to the version before
```

This stops further copies from updating to it, but those that have already done so do not go back. Publish the fix soon: they get it within a day, provided that the broken version still starts.
