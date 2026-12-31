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

/** A place that is not in the document at the moment, as when an editor has written only half the file. */
export interface Held {
  position: Position;
  height: number;
  tag: string;
  text: string;
  /** When to give up, in the time of `performance.now()`. */
  until: number;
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
/** The scroll position as last seen, whoever set it. */
let last = 0;

export function scrollTo(top: number): void {
  // WebKit cuts fractions off, always in the same direction.
  reader.scrollTop = Math.round(top);
  placed = last = reader.scrollTop;
}

/** True while handling the scroll event caused by our own `scrollTo`. */
export const isOwnScroll = () => Math.abs(reader.scrollTop - placed) < 1;

/** Returns whether the document is long enough to get there. */
export function applyAnchor(anchor: Anchor | null): boolean {
  if (!anchor) {
    scrollTo(0);
    return true;
  }
  const box = anchor.element.getBoundingClientRect();
  // A paragraph that reflowed is taller or shorter: keep the same fraction of it above the edge.
  const offset =
    anchor.offset > 0 && anchor.height > 0 ? (anchor.offset * box.height) / anchor.height : anchor.offset;
  const top = Math.max(0, reader.scrollTop + box.top - edge() + offset);
  scrollTo(top);
  return Math.abs(reader.scrollTop - top) < 2;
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

export const HOLD = 5000;
const beginning = (element: Element) => (element.textContent ?? "").slice(0, 200);

export function hold(anchor: Anchor): Held {
  const { element, height } = anchor;
  return {
    position: positionOf(anchor), height, tag: element.localName, text: beginning(element),
    until: performance.now() + HOLD,
  };
}

/** Whether the document goes on to the line where the reader was. */
export const reachesLine = (article: Element, line: number) =>
  [...article.querySelectorAll(`[${POS}]`)].some((element) => startLine(element) >= line);

/** The same text wherever it is now, otherwise the same line. `sure` if the reader's place is back. */
export function findHeld(tab: Tab, held: Held): { anchor: Anchor | null; sure: boolean } {
  const { line, offset } = held.position;
  let best: Element | null = null;
  let distance = Infinity;
  let same = 0;
  for (const element of tab.article!.querySelectorAll(`${CSS.escape(held.tag)}[${POS}]`)) {
    if (beginning(element) !== held.text) continue;
    same++;
    const away = Math.abs(startLine(element) - line);
    if (away >= distance) continue;
    best = element;
    distance = away;
  }
  return {
    anchor: best ? { element: best, offset, height: held.height } : anchorFor(tab, held.position),
    // Repeated text may be another copy of it, further up in a file that is not complete yet.
    sure: same === 1 || reachesLine(tab.article!, line),
  };
}

/** Scrolls to an element of the document and moves keyboard focus there. */
export function scrollToElement(tab: Tab, element: HTMLElement): void {
  openAncestors(element);
  const box = element.getBoundingClientRect();
  tab.anchor = { element, offset: -HEADING_GAP, height: 0 };
  tab.held = null;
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

const SAVE_EVERY = 100;
let saveTimer = 0;
let savedAt = 0;
let unsaved: Tab | null = null;

/** Closing the window gives the page no time to say goodbye, so Rust must be nearly up to date at all times. */
export function savePositionSoon(tab: Tab): void {
  unsaved = tab;
  if (saveTimer) return;
  const wait = savedAt + SAVE_EVERY - performance.now();
  if (wait <= 0) void flushPosition();
  else saveTimer = window.setTimeout(flushPosition, wait);
}

/** Must run before a tab shows another file: Rust files the position under the tab's current path. */
export function flushPosition(): Promise<void> {
  clearTimeout(saveTimer);
  saveTimer = 0;
  savedAt = performance.now();
  const tab = unsaved;
  unsaved = null;
  if (!tab?.doc || tab.doc.problem) return Promise.resolve();
  return api.savePosition(tab.id, tab.held?.position ?? positionOf(tab.anchor)).catch(console.error);
}

export function mountScroll(onScroll: (delta: number) => void): void {
  let reported = 0;
  reader.addEventListener(
    "scroll",
    () => {
      const top = reader.scrollTop;
      const end = reader.scrollHeight - reader.clientHeight;
      // The document got shorter, as when the window gets wider, and the engine moved the reader up
      // to its new end. The observer below puts them back where they were.
      if (last > end + 1 && top >= end - 1) {
        last = top;
        return;
      }
      last = top;
      const delta = top - reported;
      reported = top;
      const tab = state.active;
      if (!tab?.article) return;
      const own = isOwnScroll();
      if (!own) {
        placed = -1;
        tab.held = null;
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
