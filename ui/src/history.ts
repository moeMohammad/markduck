import { api, type Document } from "./api";
import { accept } from "./document";
import { anchorFor, applyAnchor, captureAnchor, flushPosition, positionOf, savePositionSoon, scrollToFragment } from "./scroll";
import { state, type Tab } from "./state";
import { attempt, showToast } from "./toast";

/** Notes where the reader is on the current step before leaving it. */
function leave(tab: Tab): void {
  const step = tab.steps[tab.step];
  if (step && tab.article) step.position = positionOf(captureAnchor(tab));
}

function push(tab: Tab, path: string): void {
  tab.steps.splice(tab.step + 1);
  tab.steps.push({ path, position: null });
  tab.step = tab.steps.length - 1;
}

/** Scrolls to a heading and adds a back step. */
export function goToHeading(id: string): void {
  const tab = state.active;
  if (!tab?.doc) return;
  // `#` and `#top` mean the top of the page, as in browsers.
  const top = /^(md-)?(top)?$/i.test(id);
  if (!top && !document.getElementById(id)) return showToast("That section is not in this document.");
  leave(tab);
  push(tab, tab.doc.path);
  if (!scrollToFragment(tab, id)) {
    tab.anchor = null;
    tab.held = null;
    applyAnchor(null);
  }
  savePositionSoon(tab);
}

/** The tab followed a link to another document. */
export function goToDocument(tab: Tab, doc: Document): void {
  leave(tab);
  push(tab, doc.path);
  accept(doc);
  // The same file again: `accept` patched it in place and left the scroll position alone.
  if (doc.fragment && tab === state.active) scrollToFragment(tab, doc.fragment);
}

export const canStep = (delta: number) => {
  const tab = state.active;
  return !!tab?.steps[tab.step + delta];
};

export async function step(delta: number): Promise<void> {
  const tab = state.active;
  const target = tab?.steps[tab.step + delta];
  if (!tab?.doc || !target) return;
  leave(tab);
  await flushPosition();
  if (target.path !== tab.doc.path) {
    const doc = await attempt(api.navigate(tab.id, target.path));
    if (!doc) return;
    accept(doc);
  }
  tab.step = tab.steps.indexOf(target);
  if (tab !== state.active || !target.position) return;
  tab.anchor = anchorFor(tab, target.position);
  tab.held = null;
  applyAnchor(tab.anchor);
  savePositionSoon(tab);
}
