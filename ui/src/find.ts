import { h, icon, openAncestors, pause } from "./dom";
import { BREAK, findAll, fold, lastAtMost } from "./search";
import { captureAnchor, scrollTo } from "./scroll";
import { controls, reader } from "./shell";
import { state, subscribe, type Tab } from "./state";
import { announce } from "./toast";

interface Index {
  article: Element;
  text: string;
  nodes: Text[];
  /** Offset of each node's first character in `text`. */
  starts: number[];
}

/** More ranges than this make some webviews slow, so only those around the reader are highlighted. */
const WINDOW = 1500;

const BLOCKS =
  /^(address|article|aside|blockquote|center|dd|details|div|dl|dt|figcaption|figure|h[1-6]|hr|li|ol|p|pre|section|summary|table|tbody|td|tfoot|th|thead|tr|ul|foreignObject|text|g)$/;
const SKIPPED = /^(style|script|title|desc|defs|button|template)$/;

const input = h("input", {
  type: "text", id: "find-input", "aria-label": "Find in document", placeholder: "Find",
  spellcheck: "false", autocomplete: "off", autocapitalize: "off",
});
const count = h("span", { class: "find-count" });
const previousButton = h("button", { type: "button", class: "icon-button", "aria-label": "Previous match" }, icon("up"));
const nextButton = h("button", { type: "button", class: "icon-button", "aria-label": "Next match" }, icon("down"));
const closeButton = h("button", { type: "button", class: "icon-button", "aria-label": "Close find" }, icon("close"));
const bar = h("div", { id: "find", role: "search", hidden: true }, input, count, previousButton, nextButton, closeButton);

let index: Index | null = null;
let matches: number[] = [];
let length = 0;
let current = -1;

/**
 * The match a tab is at. A node and an offset, not a range: ranges leave their text when the page
 * of a tab is taken out of the window.
 */
interface Spot {
  article: Element;
  query: string;
  current: number;
  node: Text | null;
  offset: number;
}
const spots = new WeakMap<Tab, Spot>();

export const findOpen = () => !bar.hidden;

function buildIndex(article: Element): Index {
  const nodes: Text[] = [];
  const starts: number[] = [];
  const parts: string[] = [];
  let size = 0;
  const add = (text: string) => {
    parts.push(text);
    size += text.length;
  };
  const visit = (parent: Node) => {
    for (let node = parent.firstChild; node; node = node.nextSibling) {
      if (node.nodeType === Node.TEXT_NODE) {
        const text = node as Text;
        if (!text.length) continue;
        nodes.push(text);
        starts.push(size);
        add(text.data);
      } else if (node.nodeType === Node.ELEMENT_NODE) {
        const element = node as Element;
        const name = element.localName;
        // Typeset math carries a second, invisible copy of itself; a drawn diagram hides its source.
        if (SKIPPED.test(name) || (element as HTMLElement).hidden || element.matches(".katex-mathml, .diagram-print")) continue;
        const block = BLOCKS.test(name);
        if (block) add(BREAK);
        if (name === "br") add(" ");
        visit(element);
        if (block) add(BREAK);
      }
    }
  };
  visit(article);
  return { article, text: fold(parts.join("")), nodes, starts };
}

function rangeAt(start: number): Range | null {
  if (!index) return null;
  const end = start + length;
  const first = lastAtMost(index.starts, start);
  const last = lastAtMost(index.starts, end - 1);
  const from = index.nodes[first];
  const to = index.nodes[last];
  if (!from?.isConnected || !to?.isConnected) return null;
  const range = document.createRange();
  range.setStart(from, Math.min(start - index.starts[first]!, from.length));
  range.setEnd(to, Math.min(end - index.starts[last]!, to.length));
  return range;
}

// ---- Highlighting. Neither way touches the document's own elements, so live reload is unaffected.

const native = typeof Highlight === "function" && typeof CSS !== "undefined" && !!CSS.highlights;
/** For webviews without the CSS Custom Highlight API: translucent boxes laid over the text. */
const overlay = h("div", { class: "find-overlay", "aria-hidden": "true" });

function clearHighlights(): void {
  if (native) {
    CSS.highlights.delete("find");
    CSS.highlights.delete("find-current");
  }
  overlay.remove();
}

function highlight(): void {
  clearHighlights();
  if (!findOpen() || !matches.length) return;
  let from = 0;
  let to = matches.length;
  if (to > WINDOW) {
    const middle = native ? Math.max(lastAtMost(matches, offsetAtTop()), 0) : current;
    from = Math.max(0, middle - WINDOW / 3);
    to = Math.min(matches.length, from + WINDOW);
  }
  const ranges: Range[] = [];
  for (let i = Math.floor(from); i < to; i++) {
    if (i === current) continue;
    const range = rangeAt(matches[i]!);
    if (range) ranges.push(range);
  }
  const chosen = rangeAt(matches[current] ?? -1);
  if (native) {
    CSS.highlights.set("find", new Highlight(...ranges));
    if (chosen) {
      const top = new Highlight(chosen);
      top.priority = 1;
      CSS.highlights.set("find-current", top);
    }
  } else drawOverlay(ranges, chosen);
}

function drawOverlay(ranges: Range[], chosen: Range | null): void {
  const page = reader.firstElementChild;
  if (!page) return;
  const origin = page.getBoundingClientRect();
  const height = reader.clientHeight;
  const boxes: HTMLElement[] = [];
  for (const range of chosen ? [...ranges, chosen] : ranges) {
    for (const rect of range.getClientRects()) {
      if (rect.bottom < -height || rect.top > 2 * height) continue;
      const box = h("div", { class: range === chosen ? "is-current" : "" });
      box.style.cssText = `left:${rect.left - origin.left}px;top:${rect.top - origin.top}px;width:${rect.width}px;height:${rect.height}px`;
      boxes.push(box);
    }
  }
  overlay.replaceChildren(...boxes);
  page.append(overlay);
}

// ---- Searching

/** Where the top of the window is, as an offset into the indexed text. */
function offsetAtTop(): number {
  const tab = state.active;
  if (!tab || !index) return 0;
  const element = captureAnchor(tab)?.element;
  if (!element) return 0;
  // The first text node inside or after the block at the top.
  let low = 0;
  let high = index.nodes.length;
  while (low < high) {
    const middle = (low + high) >> 1;
    const order = element.compareDocumentPosition(index.nodes[middle]!);
    if (order & Node.DOCUMENT_POSITION_PRECEDING) low = middle + 1;
    else high = middle;
  }
  return index.starts[low] ?? 0;
}

function search(): void {
  const article = state.active?.article;
  if (!article) {
    index = null;
    matches = [];
    return;
  }
  if (index?.article !== article) index = buildIndex(article);
  const query = fold(input.value);
  length = query.length;
  matches = findAll(index.text, query);
}

function report(speak: boolean): void {
  const text = !input.value ? "" : matches.length ? `${current + 1} of ${matches.length}` : "No results";
  count.textContent = text;
  bar.classList.toggle("no-results", !!input.value && !matches.length);
  previousButton.disabled = nextButton.disabled = !matches.length;
  if (speak && text) announce(text);
}

function reveal(): void {
  const range = rangeAt(matches[current] ?? -1);
  remember(range);
  if (!range) return;
  openAncestors(range.startContainer);
  // Sideways first: a long line in a code block.
  const box = range.startContainer.parentElement?.closest<HTMLElement>("pre, .md-table, .md-math-display");
  if (box) {
    const outer = box.getBoundingClientRect();
    const inner = range.getBoundingClientRect();
    if (inner.left < outer.left || inner.right > outer.right) box.scrollLeft += inner.left - outer.left - outer.width / 3;
  }
  const rect = range.getBoundingClientRect();
  const view = reader.getBoundingClientRect();
  if (rect.top < view.top + 70 || rect.bottom > view.bottom - 40) {
    scrollTo(reader.scrollTop + rect.top - view.top - view.height * 0.35);
    if (state.active) {
      state.active.anchor = captureAnchor(state.active);
      state.active.held = null;
    }
  }
}

function remember(range: Range | null): void {
  const tab = state.active;
  if (!tab?.article) return;
  const node = range ? (range.startContainer as Text) : null;
  spots.set(tab, { article: tab.article, query: input.value, current, node, offset: range?.startOffset ?? 0 });
}

/** The first match on screen or below. */
function matchInView(): number {
  const top = offsetAtTop();
  return matches.length ? Math.max(matches.findIndex((at) => at >= top), 0) : -1;
}

/** A new query starts at the first match on screen, not at the top of the document. */
function onInput(): void {
  search();
  current = matchInView();
  reveal();
  highlight();
  report(true);
}

export function stepMatch(delta: number): void {
  if (!input.value) return openFind();
  if (!findOpen()) {
    bar.hidden = false;
    onInput();
    return;
  }
  if (!matches.length) return;
  current = (current + delta + matches.length) % matches.length;
  reveal();
  highlight();
  report(true);
}

export function openFind(): void {
  if (!state.active?.article) return;
  const selected = getSelection()?.toString().trim() ?? "";
  const reopened = !findOpen();
  bar.hidden = false;
  if (selected && selected.length < 200 && !selected.includes("\n")) input.value = selected;
  input.focus();
  input.select();
  if (reopened || selected) onInput();
}

export function closeFind(): void {
  if (!findOpen()) return;
  bar.hidden = true;
  clearHighlights();
  index = null;
  matches = [];
  reader.focus({ preventScroll: true });
}

/** The document changed under an open find bar, or another tab is showing: search again and stay at the tab's match. */
async function refresh(): Promise<void> {
  index = null;
  if (!findOpen()) return;
  if (!state.active?.article) return closeFind();
  await pause();
  if (!findOpen()) return;
  search();
  const fresh = index as Index | null;
  const spot = spots.get(state.active);
  if (!fresh || spot?.article !== fresh.article || spot.query !== input.value) {
    current = matchInView();
  } else {
    const node = spot.node ? fresh.nodes.indexOf(spot.node) : -1;
    // If the text itself was replaced, the same number is the best guess.
    const wanted = node >= 0 ? lastAtMost(matches, fresh.starts[node]! + spot.offset) : spot.current;
    current = matches.length ? Math.min(Math.max(wanted, 0), matches.length - 1) : -1;
  }
  remember(rangeAt(matches[current] ?? -1));
  highlight();
  report(false);
}

export function mountFind(): void {
  controls.append(bar);
  input.addEventListener("input", onInput);
  input.addEventListener("keydown", (event) => {
    if (event.key !== "Enter" || event.isComposing) return;
    event.preventDefault();
    stepMatch(event.shiftKey ? -1 : 1);
  });
  previousButton.addEventListener("click", () => stepMatch(-1));
  nextButton.addEventListener("click", () => stepMatch(1));
  closeButton.addEventListener("click", closeFind);
  subscribe("document", () => void refresh());

  let timer = 0;
  const later = () => {
    if (!findOpen() || !matches.length || (native && matches.length <= WINDOW)) return;
    clearTimeout(timer);
    timer = window.setTimeout(highlight, 60);
  };
  reader.addEventListener("scroll", later, { passive: true, capture: true });
  addEventListener("resize", later);
}
