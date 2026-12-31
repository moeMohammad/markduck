# Contributing

Bug reports, fixes and improvements to the documentation are welcome.

**Report a bug** in the [issues](https://github.com/moeMohammad/markduck/issues). [Troubleshooting](docs/troubleshooting.md#reporting-a-bug) says what to include. Security problems go through [SECURITY.md](SECURITY.md) instead.

**Suggest a feature** in an issue before you build it. MarkDuck is meant to stay small, and [some things](docs/product.md#scope) will never be part of it. [TODO.md](TODO.md) lists open work. Trying the manual checks on a Mac, on Windows or on GNOME helps the most at the moment.

**Send a change:**

1. Set up the project: [development.md](docs/development.md).
2. Keep the pull request to one thing. Add a test if it can be tested.
3. Run the quick checks from [testing.md](docs/testing.md#the-quick-ones). CI runs everything else on all three systems.
4. If users will notice the change, add a line to `CHANGELOG.md` under "Unreleased", and correct the page in `docs/` that describes it.

A new dependency needs a [reason](docs/versioning.md#dependency-policy).

Contributions are under the [MIT license](LICENSE), like the rest of the project.
