import { api } from "./api";
import { activate } from "./document";
import { h, icon } from "./dom";
import { labels } from "./labels";
import { flushPosition } from "./scroll";
import { strip } from "./shell";
import { publish, state, subscribe, type Tab } from "./state";
import { attempt } from "./toast";

const buttons = new Map<Tab, { box: HTMLElement; tab: HTMLElement; name: HTMLElement; folder: HTMLElement; close: HTMLElement }>();
let dragging = false;

function create(tab: Tab) {
  const name = h("span", { class: "tab-name" });
  const folder = h("span", { class: "tab-folder" });
  const button = h("button", { type: "button", role: "tab", class: "tab", "aria-controls": "reader" }, name, folder);
  const close = h("button", { type: "button", class: "tab-close", tabindex: "-1" }, icon("close"));
  const box = h("div", { class: "tab-box", role: "presentation" }, button, close);

  close.addEventListener("click", () => void closeTab(tab));
  // Middle button: `auxclick` closes, `mousedown` would start autoscroll.
  box.addEventListener("mousedown", (event) => event.button === 1 && event.preventDefault());
  box.addEventListener("auxclick", (event) => event.button === 1 && void closeTab(tab));
  button.addEventListener("click", () => activate(tab));
  button.addEventListener("pointerdown", (event) => event.button === 0 && startDrag(event, tab, box));
  button.addEventListener("keydown", (event) => onKey(event, tab));
  return { box, tab: button, name, folder, close };
}

function onKey(event: KeyboardEvent, tab: Tab): void {
  if (event.ctrlKey || event.metaKey || event.altKey) return;
  const tabs = visible();
  const index = tabs.indexOf(tab);
  const target = {
    ArrowLeft: tabs.at(index - 1),
    ArrowRight: tabs[(index + 1) % tabs.length],
    Home: tabs[0],
    End: tabs.at(-1),
  }[event.key];
  if (target) {
    activate(target);
    buttons.get(target)?.tab.focus();
  } else if (event.key === "Delete") {
    void closeTab(tab);
  } else return;
  event.preventDefault();
  event.stopPropagation();
}

const visible = () => state.tabs.filter((tab) => tab.doc);

function render(): void {
  if (dragging) return;
  const tabs = visible();
  for (const [tab, { box }] of buttons) {
    if (!tabs.includes(tab)) {
      box.remove();
      buttons.delete(tab);
    }
  }
  const texts = labels(tabs.map((tab) => tab.doc!));
  tabs.forEach((tab, i) => {
    if (!buttons.has(tab)) buttons.set(tab, create(tab));
    const parts = buttons.get(tab)!;
    const active = tab === state.active;
    parts.name.textContent = texts[i]!.name;
    parts.folder.textContent = texts[i]!.folder;
    parts.tab.title = tab.doc!.path;
    parts.tab.setAttribute("aria-selected", String(active));
    parts.tab.tabIndex = active ? 0 : -1;
    parts.close.setAttribute("aria-label", `Close ${texts[i]!.name}`);
    parts.box.classList.toggle("is-active", active);
    // Moving a node loses its focus, so only touch what is out of place.
    if (strip.children[i] !== parts.box) strip.insertBefore(parts.box, strip.children[i] ?? null);
  });
  strip.hidden = tabs.length < 2;
  if (state.active && buttons.has(state.active)) {
    buttons.get(state.active)!.box.scrollIntoView({ block: "nearest", inline: "nearest" });
  }
}

export async function closeTab(tab: Tab | null): Promise<void> {
  if (!tab) return void attempt(api.quit());
  const index = state.tabs.indexOf(tab);
  if (index < 0) return;
  if (tab === state.active) await flushPosition();
  if (!state.tabs.includes(tab)) return;
  state.tabs.splice(state.tabs.indexOf(tab), 1);
  if (tab === state.active && state.tabs.length) {
    const next = [...state.tabs.slice(index), ...state.tabs.slice(0, index).reverse()].find((other) => other.doc);
    if (next) activate(next);
  }
  publish("tabs");
  await attempt(api.closeTab(tab.id));
  if (!state.tabs.length) await attempt(api.quit());
}

export function stepTab(delta: number): void {
  const tabs = visible();
  if (tabs.length < 2 || !state.active) return;
  activate(tabs[(tabs.indexOf(state.active) + delta + tabs.length) % tabs.length]!);
}

/** Ctrl+9 is the last tab, as in browsers with more than nine. */
export function goToTab(number: number): void {
  const tabs = visible();
  const tab = number === 9 ? tabs.at(-1) : tabs[number - 1];
  if (tab) activate(tab);
}

function startDrag(down: PointerEvent, tab: Tab, box: HTMLElement): void {
  const others = () => ([...strip.children] as HTMLElement[]).filter((child) => child !== box);
  let origin = down.clientX;

  const move = (event: PointerEvent) => {
    if (!dragging) {
      if (Math.abs(event.clientX - origin) < 5) return;
      dragging = true;
      box.setPointerCapture(down.pointerId);
      box.classList.add("is-dragging");
      activate(tab);
    }
    let offset = event.clientX - origin;
    box.style.transform = `translateX(${offset}px)`;
    const own = box.getBoundingClientRect();
    for (const other of others()) {
      const { left, width } = other.getBoundingClientRect();
      const isBefore = !!(other.compareDocumentPosition(box) & Node.DOCUMENT_POSITION_FOLLOWING);
      const passed = isBefore ? own.left < left + width / 2 : own.right > left + width / 2;
      if (!passed) continue;
      const before = box.offsetLeft;
      if (isBefore) strip.insertBefore(box, other);
      else strip.insertBefore(box, other.nextSibling);
      // The tab has a new home; measure the drag from there so it stays under the pointer.
      origin += box.offsetLeft - before;
      offset = event.clientX - origin;
      box.style.transform = `translateX(${offset}px)`;
      break;
    }
  };

  const finish = () => {
    removeEventListener("pointermove", move);
    removeEventListener("pointerup", finish);
    removeEventListener("pointercancel", finish);
    if (!dragging) return;
    dragging = false;
    box.style.transform = "";
    box.classList.remove("is-dragging");
    const order = [...strip.children];
    const place = (item: Tab) => order.indexOf(buttons.get(item)?.box as Element);
    state.tabs.sort((a, b) => place(a) - place(b));
    publish("tabs");
  };

  addEventListener("pointermove", move);
  addEventListener("pointerup", finish);
  addEventListener("pointercancel", finish);
}

export function mountTabs(): void {
  subscribe("tabs", render);
  // A mouse wheel scrolls a strip that is too long.
  strip.addEventListener(
    "wheel",
    (event) => {
      if (event.deltaX) return;
      strip.scrollLeft += event.deltaY;
    },
    { passive: true },
  );
}
