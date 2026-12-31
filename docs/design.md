# Design

Type, spacing and one accent colour. No shadows, no gradients, no decorative icons. What the parts do is in [product.md](product.md).

The values live in `ui/src/tokens.css`. `app.css` styles the window, `prose.css` the document, `print.css` the paper. `theme-palette.ts` repeats the colours that Mermaid needs as literals; a unit test fails when the two disagree.

## Type

- The system's interface font for text and its monospace font for code. MarkDuck bundles no text fonts. The only bundled fonts are KaTeX's, for formulas.
- Body text is 17 px with a line height of 1.65, in a column of 41 em, about 72 characters.
- Headings stand out by size, weight and space. There are no rules beneath them.
- Links keep the colour of the text and have an underline in the accent colour.
- Everything in the document is measured in `em`, so the text size (70 to 250 %) scales the page as a whole. The window's own parts are in `px` and do not change with it.

## Colours

| Token | Use | Light | Dark |
|---|---|---|---|
| `--bg` | Background | `#FDFDFC` | `#161615` |
| `--text` | Text | `#1F1F1E` | `#E4E4E1` |
| `--muted` | Secondary text | `#6B6B68` | `#9A9A95` |
| `--border` | Hairlines | `#E7E7E4` | `#2C2C2A` |
| `--line-strong` | Lines that carry meaning: checkboxes, table heads | `#8A8A85` | `#85857F` |
| `--code-bg` | Behind code | `#F5F5F3` | `#1F1F1D` |
| `--hover` | Under the pointer | `#EFEFEC` | `#272725` |
| `--accent` | Duck yellow: links, focus, "this one" | `#B07D00` | `#F2B705` |
| `--find` | Matches | `#FFE08A` | `#6B5200` |
| `--find-current` | The current match, with dark text | `#F2B705` | `#F2B705` |

The accent means "here" or "this one": the active tab, the current section, the focus ring, a checked task. It is not used as decoration.

Code uses six hues for fourteen kinds of token, because code should be easy to scan and not colourful. The kinds are listed at the top of `crates/markduck-core/src/highlight.rs`.

The theme follows the system and changes while the app is open. There is no switch. `src-tauri/src/window.rs` sets the same background on the window itself, so that nothing flashes before the page is there.

## Motion

Short fades of 140 ms, nothing else. There are none when the system asks for reduced motion.

## The duck

It appears in the app icon and on the empty screen, and nowhere else. The sources are `src-tauri/icons/icon.svg` and `ui/src/duck.svg`.

## Words

Messages are one plain sentence that says what happened: "“notes.md” does not exist." No exclamation marks, no apologies, no error codes. The interface is in English only.

## Accessibility

- Everything works from the keyboard, and the focus is visible. Boxes that scroll sideways can be reached with `Tab`.
- Body text, secondary text and every code colour have at least 4.5:1 contrast on their background (WCAG AA); accent and meaningful lines at least 3:1. `ui/unit/colours.test.ts` checks this.
- Tabs, menu, dialog and outline carry the matching roles and labels. Changes that are only visible, such as the number of matches, are announced through a live region.
- HTML in a document cannot pretend to be a part of the app: landmarks such as `<main>` and `<nav>` become plain blocks.
- Each paragraph finds its own direction, so Arabic and Hebrew text reads correctly in any document.
- Windows' high contrast mode keeps the marker of the active tab and section.

The roles, names and focus are checked by the [UI tests](testing.md). No one has gone through the app with a real screen reader yet; see [TODO.md](../TODO.md).
