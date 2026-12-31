<h1 align="center">
  <a href="https://example.com/pond"><img src="images/logo.png" alt="Pond" width="200"></a>
  <br>
  Pond
  <br>
</h1>

<h4 align="center">A tiny message queue that floats on top of <a href="https://sqlite.org" target="_blank">SQLite</a>.</h4>

<p align="center">
  <a href="https://example.com/ci"><img src="https://img.shields.io/badge/build-passing-green.svg" alt="Build status"></a>
  <a href="https://example.com/crate"><img src="https://img.shields.io/badge/version-2.1.0-blue.svg" alt="Version"></a>
  <a href="#license"><img src="https://img.shields.io/badge/license-MIT-lightgrey.svg" alt="License: MIT"></a>
</p>

<p align="center">
  <a href="#key-features">Key features</a> •
  <a href="#getting-started">Getting started</a> •
  <a href="#configuration">Configuration</a> •
  <a href="#license">License</a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://example.com/demo-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="https://example.com/demo-light.png">
  <img alt="A terminal showing two ducks exchanging messages" src="https://example.com/demo-light.png">
</picture>

## Key Features

* **One file.** Your queue is a SQLite database; back it up with `cp`.
* **At-least-once delivery** with visibility timeouts
* Works on Linux, macOS and Windows
  - ARM too :strawberry:
* No daemon, no configuration, no surprises

> [!NOTE]
> Pond is for one machine. For more than one, use something larger.

## Getting Started

You need [Rust](https://rustup.rs) 1.85 or later. From your command line:

```bash
# Install the command line tool
$ cargo install pond-cli

# Put something in, and take it out again
$ echo "quack" | pond push greetings
$ pond pop greetings
```

Or as a library:

```rust
use pond::{Pond, Message};

fn main() -> pond::Result<()> {
    let pond = Pond::open("ducks.db")?;
    pond.push("greetings", Message::new("quack"))?;

    while let Some(message) = pond.pop("greetings")? {
        println!("{}", message.body()); // prints "quack"
        message.done()?;
    }
    Ok(())
}
```

## Configuration

| Variable | Default | Meaning |
|---|:-:|---|
| `POND_PATH` | `pond.db` | Where the database lives |
| `POND_TIMEOUT` | `30s` | How long a message stays hidden after `pop`, for instance `500ms`, `30s` or `5m`[^timeout] |
| `POND_JOURNAL` | `wal` | Passed to SQLite, see [its documentation](https://sqlite.org/pragma.html#pragma_journal_mode) |

[^timeout]: Longer than your slowest worker needs, or messages are delivered twice.

<details>
<summary><b>All commands</b></summary>
<br>

| Command | |
|---|---|
| `push <queue>` | Reads one message from standard input |
| `pop <queue>` | Prints the oldest message |
| `peek <queue>` | The same, but leaves it there |

</details>

## Roadmap

- [x] Dead letter queues
- [x] ~~Python 2 bindings~~ Python bindings
- [ ] A dashboard, see #42

## Documentation

- [Design notes](docs/design.md) and the [file format](docs/format.md#pages)
- [Changelog](CHANGELOG.md)
- Questions: <mailto:pond@example.com>

## License

[MIT](LICENSE) © 2026 The Pond Authors

---

<sub>Made with :duck: and <kbd>Ctrl</kbd>+<kbd>C</kbd>.</sub>
