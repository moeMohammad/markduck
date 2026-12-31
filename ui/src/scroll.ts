import { api, type Position } from "./api";
import { openAncestors } from "./dom";
import { reader } from "./shell";
import { state, type Tab } from "./state";

/** The block at the top edge of the window, and how far it is scrolled past that edge. */
export interface Anchor {
  element: Element;
  offset: number;
  height: number;
}

const POS = "data-sourcepos";
/** Blocks that scroll or draw on their own; what is inside says nothing about reading progress. */
const ATOMIC = ".md-code, .md-math, .md-mermaid, pre, svg, picture, p, h1, h2, h3, h4, h5, h6";
const HEADING_GAP = 28;

export const startLine = (element: Element) => parseInt(element.getAttribute(POS) ?? "", 10);

/** Finds the block at a height by halving, so cost does not grow with the document. */
function blockAt(root: Element, y: number): Element | null {
  let best: Element | null = null;
  let parent: Element | null = root;
  while (parent) {
    const children: HTMLCollection = parent.children;
    const closed: boolean = parent instanceof HTMLDetailsElement && !parent.open;
    let low = 0;
    let high: number = closed ? Math.min(1, children.length) : children.length;
    const end: number = high;
    while (low < high) {
      const middle = (low + high) >> 1;
      if (children[middle]!.getBoundingClientRect().bottom > y) high = middle;
      else low = middle + 1;
    }
    const child: Element | undefined = low < end ? children[low] : undefined;
    if (!child) break;
    if (child.hasAttribute(POS)) best = child;
    if (child.getBoundingClientRect().top >= y || child.matches(ATOMIC)) break;
    parent = child;
  }
  return best;
}

const edge = () => reader.getBoundingClientRect().top;

/** Null means "at the very top", which stays the top whatever changes. */
export function captureAnchor(tab: Tab): Anchor | null {
  if (!tab.article || reader.scrollTop <= 0) return null;
  const top = edge();
  const element = blockAt(tab.article, top);
  if (!element) return null;
  const box = element.getBoundingClientRect();
  return { element, offset: top - box.top, height: box.height };
}

/** The scroll position this module set last. Seeing it again means the reader did not scroll. */
let placed = -1;

export function scrollTo(top: number): void {
  // WebKit cuts fractions off, always in the same direction.
  reader.scrollTop = Math.round(top);
  placed = reader.scrollTop;
}

/** True while handling the scroll event caused by our own `scrollTo`. */
export const isOwnScroll = () => Math.abs(reader.scrollTop - placed) < 1;

export function applyAnchor(anchor: Anchor | null): void {
  if (!anchor) return scrollTo(0);
  const box = anchor.element.getBoundingClientRect();
  // A paragraph that reflowed is taller or shorter: keep the same fraction of it above the edge.
  const offset =
    anchor.offset > 0 && anchor.height > 0 ? (anchor.offset * box.height) / anchor.height : anchor.offset;
  scrollTo(reader.scrollTop + box.top - edge() + offset);
}

/** The last block starting at or before a line. Footnotes sit at the end with early lines, so scan all. */
function blockForLine(article: Element, line: number): Element | null {
  let best: Element | null = null;
  let bestLine = 0;
  for (const element of article.querySelectorAll(`[${POS}]`)) {
    const start = startLine(element);
    if (start <= line && start >= bestLine && !element.closest(".md-footnotes")) {
      best = element;
      bestLine = start;
    }
  }
  return best;
}

export function positionOf(anchor: Anchor | null): Position {
  if (!anchor) return { line: 1, offset: 0 };
  return { line: startLine(anchor.element), offset: Math.round(anchor.offset) };
}

export function anchorFor(tab: Tab, position: Position): Anchor | null {
  if (!tab.article || (position.line <= 1 && position.offset <= 0)) return null;
  const element = blockForLine(tab.article, position.line);
  // Height 0: the saved offset is in pixels and must not be rescaled.
  return element && { element, offset: position.offset, height: 0 };
}

/** Scrolls to an element of the document and moves keyboard focus there. */
export function scrollToElement(tab: Tab, element: HTMLElement): void {
  openAncestors(element);
  const box = element.getBoundingClientRect();
  tab.anchor = { element, offset: -HEADING_GAP, height: 0 };
  scrollTo(reader.scrollTop + box.top - edge() - HEADING_GAP);
  if (!element.matches("a[href], button, summary")) element.tabIndex = -1;
  element.focus({ preventScroll: true });
}

export function scrollToFragment(tab: Tab, id: string): boolean {
  const element = document.getElementById(id);
  if (!element || !tab.article?.contains(element)) return false;
  scrollToElement(tab, element);
  return true;
}

let saveTimer = 0;
let unsaved: Tab | null = null;

export function savePositionSoon(tab: Tab): void {
  unsaved = tab;
  clearTimeout(saveTimer);
  saveTimer = window.setTimeout(flushPosition, 400);
}

/** Must run before a tab shows another file: Rust files the position under the tab's current path. */
export function flushPosition(): Promise<void> {
  clearTimeout(saveTimer);
  const tab = unsaved;
  unsaved = null;
  if (!tab?.doc || tab.doc.problem) return Promise.resolve();
  return api.savePosition(tab.id, positionOf(tab.anchor)).catch(console.error);
}

export function mountScroll(onScroll: (delta: number) => void): void {
  let last = 0;
  reader.addEventListener(
    "scroll",
    () => {
      const top = reader.scrollTop;
      const delta = top - last;
      last = top;
      const tab = state.active;
      if (!tab?.article) return;
      const own = isOwnScroll();
      if (!own) {
        placed = -1;
        tab.anchor = captureAnchor(tab);
      }
      savePositionSoon(tab);
      onScroll(own ? 0 : delta);
    },
    { passive: true },
  );

  // Images, diagrams, text size, the outline panel and the window itself all change the layout
  // above the reader. WebKit has no scroll anchoring of its own, so do it here for every webview.
  const observer = new ResizeObserver(() => {
    if (state.active?.article) applyAnchor(state.active.anchor);
  });
  new MutationObserver(() => {
    observer.disconnect();
    if (reader.firstElementChild) observer.observe(reader.firstElementChild);
  }).observe(reader, { childList: true });

  document.addEventListener("visibilitychange", () => document.hidden && void flushPosition());
  addEventListener("pagehide", () => void flushPosition());
  addEventListener("blur", () => void flushPosition());
}
