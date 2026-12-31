import { goToHeading } from "./history";
import { h } from "./dom";
import { outlinePanel, reader } from "./shell";
import { publish, state, subscribe } from "./state";

const narrow = matchMedia("(max-width: 899px)");
let open = false;
let entries: { target: HTMLElement; item: HTMLElement }[] = [];
let current: HTMLElement | null = null;
let shownHtml: string | null = null;

export const outlineOpen = () => open && !outlinePanel.hidden;
export const hasOutline = () => !!state.active?.doc?.outline.length;

export function toggleOutline(wanted = !open): void {
  open = wanted && hasOutline();
  render();
  publish("settings");
  if (open) (current ?? entries[0]?.item)?.focus({ preventScroll: true });
  else reader.focus({ preventScroll: true });
}

function render(): void {
  const doc = state.active?.doc;
  const show = open && hasOutline();
  outlinePanel.hidden = !show;
  if (!show || !doc) return;
  const html = JSON.stringify(doc.outline);
  if (html !== shownHtml || entries.some(({ target }) => !target.isConnected)) {
    shownHtml = html;
    // Documents do not always start at level one, nor step by one.
    const levels = [...new Set(doc.outline.map((heading) => heading.level))].sort((a, b) => a - b);
    entries = [];
    const items = doc.outline.map((heading) => {
      const depth = Math.min(levels.indexOf(heading.level), 4);
      const item = h("button", { type: "button", class: `outline-item depth-${depth}`, title: heading.text }, heading.text);
      item.addEventListener("click", () => {
        if (narrow.matches) toggleOutline(false);
        goToHeading(heading.id);
      });
      const target = document.getElementById(heading.id);
      if (target) entries.push({ target, item });
      return h("li", {}, item);
    });
    outlinePanel.replaceChildren(h("ul", {}, ...items));
    current = null;
  }
  markCurrent();
}

/** The last heading above the upper part of the window. */
export function markCurrent(): void {
  if (outlinePanel.hidden || !entries.length) return;
  const line = reader.getBoundingClientRect().top + 96;
  let low = 0;
  let high = entries.length;
  while (low < high) {
    const middle = (low + high) >> 1;
    if (entries[middle]!.target.getBoundingClientRect().top <= line) low = middle + 1;
    else high = middle;
  }
  // At the very end the last headings may never reach the top.
  const atEnd = reader.scrollTop > 0 && reader.scrollTop + reader.clientHeight >= reader.scrollHeight - 2;
  let index = Math.max(0, low - 1);
  if (atEnd) while (index + 1 < entries.length && entries[index + 1]!.target.getBoundingClientRect().top < innerHeight / 2) index++;
  const item = entries[index]!.item;
  if (item === current) return;
  current?.removeAttribute("aria-current");
  item.setAttribute("aria-current", "location");
  current = item;
  // Not scrollIntoView: it would also scroll the document in some webviews.
  const box = item.getBoundingClientRect();
  const frame = outlinePanel.getBoundingClientRect();
  if (box.top < frame.top + 60) outlinePanel.scrollTop += box.top - frame.top - 60;
  else if (box.bottom > frame.bottom - 20) outlinePanel.scrollTop += box.bottom - frame.bottom + 20;
}

export function mountOutline(): void {
  subscribe("document", render);
  outlinePanel.addEventListener("keydown", (event) => {
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (!step || event.ctrlKey || event.metaKey || event.altKey) return;
    const items = [...outlinePanel.querySelectorAll<HTMLElement>(".outline-item")];
    items[items.indexOf(document.activeElement as HTMLElement) + step]?.focus();
    event.preventDefault();
  });
  // In a narrow window the panel covers the text; a click on the text puts it away.
  reader.addEventListener("pointerdown", () => {
    if (narrow.matches && outlineOpen()) toggleOutline(false);
  });
}
