// Lists, quotes and tables put their bullets, bars and columns on the side where reading starts.
// `dir="auto"` would find that side from the first letter, but it counts code and our own
// "Note", and it finds nothing in an element whose children carry a `dir` themselves.

const RTL = /[\u0590-\u08ff\ufb1d-\ufdff\ufe70-\ufefe\u{10800}-\u{10fff}\u{1e800}-\u{1efff}]/u;
const BLOCKS = "ul, ol, dl, blockquote, details, .md-alert, .md-table, .md-footnotes";
const NOT_PROSE = "pre, code, kbd, samp, .md-math, .md-alert-title, .md-footnote-back";

function direction(block: Element): "rtl" | "ltr" | null {
  const texts = document.createTreeWalker(block, NodeFilter.SHOW_TEXT);
  while (texts.nextNode()) {
    const text = texts.currentNode;
    const letter = /\p{L}/u.exec(text.nodeValue!)?.[0];
    if (letter && !text.parentElement!.closest(NOT_PROSE)) return RTL.test(letter) ? "rtl" : "ltr";
  }
  return null;
}

/** Does nothing at all in documents without right-to-left letters. */
export function setDirections(root: ParentNode, html: string): void {
  if (!RTL.test(html)) return;
  const written = new Set(root.querySelectorAll("[dir]"));
  for (const block of root.querySelectorAll(BLOCKS)) {
    const nearest = block.closest("[dir]");
    if (nearest && written.has(nearest)) continue;
    const found = direction(block);
    if (found) block.setAttribute("dir", found);
  }
}
