import { api, type Document, type TabId } from "./api";
import { addCopyButtons } from "./copy";
import { h } from "./dom";
import { afterFirstFrame } from "./firstframe";
import { updateImageNotice } from "./images";
import { watchImages, withImages } from "./missing";
import { fill, patch } from "./patch";
import { problemScreen } from "./screens";
import {
  anchorFor, applyAnchor, captureAnchor, findHeld, flushPosition, HOLD, hold, isOwnScroll, reachesLine, scrollTo,
  scrollToFragment,
} from "./scroll";
import { gone, reader } from "./shell";
import { findTab, newTab, publish, state, type Tab } from "./state";
import { announce, attempt } from "./toast";

/** Takes a document from Rust: opens it, patches it in place, or ignores it if it is out of date. */
export function accept(doc: Document): Tab {
  const tab = findTab(doc.tab) ?? newTab(doc.tab);
  const shown = tab.doc;
  if (shown && doc.revision < shown.revision) return tab;

  const inPlace = shown && tab.article && shown.path === doc.path && !shown.problem && !doc.problem;
  tab.doc = doc;
  if (inPlace) update(tab, shown.html, doc.html);
  // Pages of background tabs are made when they are first shown.
  else if (tab === state.active) build(tab, doc);
  else discard(tab);

  if (!tab.steps.length) {
    tab.steps = [{ path: doc.path, position: null }];
    tab.step = 0;
  }
  if (tab === state.active) {
    if (!inPlace) {
      mountPage(tab);
      place(tab, doc);
    }
    refresh();
  }
  publish("tabs");
  return tab;
}

function discard(tab: Tab): void {
  tab.page = tab.article = tab.anchor = tab.held = null;
}

function build(tab: Tab, doc: Document): void {
  discard(tab);
  if (doc.problem) {
    tab.page = problemScreen(tab, doc.problem);
    return;
  }
  tab.article = h("article", { class: "doc" });
  tab.page = h("div", { class: "page" }, h("div", { class: "notices" }), tab.article);
  watchImages(tab.article);
  fill(tab.article, doc.html);
  updateNotices(tab);
}

function update(tab: Tab, previous: string, next: string): void {
  const live = tab === state.active;
  // Measuring again after our own scrolling would add up rounding errors, one per save.
  const anchor = live && !isOwnScroll() ? captureAnchor(tab) : tab.anchor;
  // A file caught while it is being written may lack the place where the reader is.
  const held = tab.held && performance.now() < tab.held.until ? tab.held : null;
  const wanted = held ?? (anchor && hold(anchor));
  // Neighbours to hold on to if the anchor itself is removed by this change.
  const others = anchor && live ? following(anchor.element) : [];

  const article = tab.article!;
  withImages(article, () => patch(article, previous, next));
  updateNotices(tab);

  let there = true;
  if (held) {
    const found = findHeld(tab, held);
    tab.anchor = found.anchor;
    there = found.sure;
  } else if (!anchor || article.contains(anchor.element)) {
    tab.anchor = anchor;
  } else {
    const other = others.find(([element]) => article.contains(element));
    tab.anchor = other
      ? { element: other[0], offset: other[1], height: 0 }
      : anchorFor(tab, wanted!.position);
    there = !!other || reachesLine(article, wanted!.position.line);
  }
  const reached = !live || applyAnchor(tab.anchor);
  tab.held = wanted && !(there && reached) ? { ...wanted, until: performance.now() + HOLD } : null;
}

function following(element: Element): [Element, number][] {
  const result: [Element, number][] = [];
  const top = reader.getBoundingClientRect().top;
  for (let node: Element | null = element; node && node.tagName !== "ARTICLE"; node = node.parentElement) {
    for (let next = node.nextElementSibling; next && result.length < 12; next = next.nextElementSibling) {
      result.push([next, top - next.getBoundingClientRect().top]);
    }
  }
  return result;
}

function updateNotices(tab: Tab): void {
  const box = tab.page!.querySelector(".notices")!;
  const wanted = tab.doc!.notices;
  const old = [...box.querySelectorAll(".notice-text")].map((line) => line.textContent);
  if (wanted.join("\n") !== old.join("\n")) {
    for (const line of box.querySelectorAll(".notice-text")) line.remove();
    box.prepend(...wanted.map((text) => h("p", { class: "notice notice-text" }, text)));
    if (tab === state.active && wanted.length) announce(wanted.join(" "));
  }
  updateImageNotice(tab, box);
}

/** Puts the tab's page in the window without disturbing the pages of other tabs. */
export function mountPage(tab: Tab | null, fallback?: HTMLElement): void {
  const page = tab?.page ?? fallback;
  if (page) reader.replaceChildren(page);
  else reader.replaceChildren();
}

/** Initial scroll position of a freshly opened document. A link to a heading beats memory. */
function place(tab: Tab, doc: Document): void {
  tab.page!.dataset.seen = "yes";
  if (!tab.article) return scrollTo(0);
  if (doc.fragment && scrollToFragment(tab, doc.fragment)) return;
  tab.anchor = doc.position ? anchorFor(tab, doc.position) : null;
  applyAnchor(tab.anchor);
}

function refresh(): void {
  const doc = state.active?.doc;
  gone.hidden = !doc?.gone;
  publish("document");
  void decorate();
}

let decorating = 0;

/** Everything the reader can do without for a moment. The window is already showing the text. */
async function decorate(): Promise<void> {
  const run = ++decorating;
  await afterFirstFrame();
  const tab = state.active;
  if (run !== decorating || !tab?.article || !tab.doc) return;
  const { article, doc } = tab;
  const cancelled = () => run !== decorating;
  addCopyButtons(article);
  makeScrollable(article);
  if (doc.hasMath) await import("./math").then((math) => math.typeset(article, cancelled)).catch(console.error);
  if (doc.hasMermaid && !cancelled()) {
    await import("./mermaid").then((mermaid) => mermaid.draw(article, doc.remoteAllowed, cancelled)).catch(console.error);
  }
  if (!cancelled()) publish("document");
}

export const redecorate = () => void decorate();

/** Boxes that scroll sideways must be reachable from the keyboard; the others should not be tab stops. */
function makeScrollable(article: HTMLElement): void {
  const boxes = [...article.querySelectorAll<HTMLElement>(".md-code > pre, .md-table, .md-math-display")];
  const wide = boxes.map((box) => box.scrollWidth > box.clientWidth + 1);
  boxes.forEach((box, i) => {
    if (wide[i]) box.tabIndex = 0;
    else box.removeAttribute("tabindex");
  });
}

export function activate(tab: Tab | null): void {
  if (tab === state.active && reader.firstElementChild) return;
  void flushPosition();
  const first = tab && !tab.page?.dataset.seen;
  state.active = tab;
  if (tab?.doc && !tab.page) build(tab, tab.doc);
  if (tab?.page) {
    mountPage(tab);
    if (first && tab.doc) {
      place(tab, tab.doc);
    } else {
      applyAnchor(tab.anchor);
    }
  } else {
    mountPage(null);
    scrollTo(0);
  }
  reader.focus({ preventScroll: true });
  if (tab?.doc?.notices.length && first) announce(tab.doc.notices.join(" "));
  void api.activated(tab?.id ?? null).catch(console.error);
  publish("tabs");
  refresh();
}

/** Fetches a document an event told us about. */
export async function fetchDocument(id: TabId): Promise<void> {
  const doc = await attempt(api.document(id));
  // The tab may have been closed while the document was on its way.
  if (doc && findTab(id)) accept(doc);
}
