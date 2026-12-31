---
title: Kitchen sink
tags: [markdown, "a < b"]
draft: false
---

# Kitchen *sink* :duck:

Setext heading
--------------

A paragraph with *emphasis*, **strong**, ***both***, ~~struck~~, `code <b>`, a hard  
break and a backslash\
break. Escapes: \*not emphasis\*, &copy; &amp; &lt;tag&gt;.

## Links

[inline](https://example.com/a?b=1&c=2 "A title"), [reference], [another Markdown file](docs/guide.md#set-up),
[a heading](#code-blocks), <https://example.com/auto>, bare https://example.com/bare. and www.example.com,
mail to duck@example.com, [Windows](C:\docs\notes.md), [with space](<my file.md>), [unicode](docs/日本語.md).

[reference]: https://example.org/ref 'Reference title'

## Lists

- one
- two
  - nested

    with a paragraph
  - more
- three

7. seven
8. eight
   1. inner

### Tasks

- [ ] to do
- [x] done with **bold**
  - [ ] nested

## Quotes and alerts

> A quote
> > nested, with `code`

> [!NOTE]
> Useful information.

> [!TIP]
> Helpful advice.

> [!IMPORTANT]
> Key information.

> [!WARNING]
> Urgent.
>
> - with a list

> [!CAUTION] Mind the gap
> A custom title.

## Code blocks

```rust
fn main() {
    println!("Hello, <world>"); // comment
}
```

``` js {1,3}
const a = `x ${1 + 2}`;
```

```
plain <text>
```

    indented & code

~~~unknown-language
left alone
~~~

## Tables

| Left | Centre | Right |
|:-----|:------:|------:|
| a | `b \| c` | 1 |
| *d* | | 22 |

## Images

![Local](images/duck%20pond.png "A pond") ![Remote](https://example.com/badge.svg)
[![Linked badge](https://example.com/build.svg)](https://example.com/build)

## Footnotes

First[^one], second[^long-name], first again[^one].

[^one]: A short note.
[^long-name]: A longer one.

    With a second paragraph and `code`.

    - and a list
[^unused]: Not shown.

## Raw HTML

<details>
<summary>More <b>here</b></summary>

Markdown **inside**.

```sh
echo "still highlighted"
```

</details>

<p align="center">
  <img src="logo.png" width="120" alt="Logo"><br>
  Press <kbd>Ctrl</kbd>+<kbd>C</kbd>, H<sub>2</sub>O, x<sup>2</sup>
</p>

<table>
<tr><th>Raw</th><th align="right">Table</th></tr>
<tr><td>

- with a list

</td><td>b</td></tr>
</table>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="dark.png 1x, dark@2x.png 2x">
  <img alt="Themed" src="light.png">
</picture>

## Emoji

:rocket: :+1: :not-an-emoji: 🦆

## Same

### Same

#### Same

* * *

The end.
