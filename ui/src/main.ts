import "./tokens.css";
import "./app.css";
import "./prose.css";
import "./print.css";
import { api, on } from "./api";
import { runFrom } from "./commands";
import { mountContextMenu } from "./contextmenu";
import { accept, activate, fetchDocument, redecorate } from "./document";
import { mountFind } from "./find";
import { beginFirstFrame } from "./firstframe";
import { mountLinks } from "./links";
import { mountMenu, onReaderScroll } from "./menu";
import { markCurrent, mountOutline } from "./outline";
import { mountPrint } from "./print";
import { showEmpty } from "./screens";
import { mountScroll } from "./scroll";
import { drop, gone, mountShell } from "./shell";
import { mountShortcuts } from "./shortcuts";
import { findTab, newTab, publish, state, subscribe } from "./state";
import { mountTabs } from "./tabs";
import { applyTextSize, textSizePending } from "./textsize";
import { dark } from "./theme";
import { announce, attempt, mountToast } from "./toast";

/** Rust names a tab before its document is here. Order in the strip is the order of the events. */
async function open(id: number, show: boolean): Promise<void> {
  const tab = findTab(id) ?? newTab(id);
  if (show) {
    for (const other of state.tabs) other.wanted = other === tab;
  }
  if (!tab.doc) await fetchDocument(id);
  if (!tab.doc || !findTab(id)) return;
  if (tab.wanted) {
    tab.wanted = false;
    activate(tab);
  }
}

const listeners = [
  on("document_opened", ({ tab, activate }) => void open(tab, activate || !(state.active || state.tabs.some((other) => other.wanted)))),
  on("tab_activated", ({ tab }) => void open(tab, true)),
  on("document_updated", ({ tab }) => void fetchDocument(tab)),
  on("document_missing", ({ tab: id }) => {
    const tab = findTab(id);
    if (!tab?.doc) return;
    tab.doc.gone = true;
    if (tab !== state.active) return;
    gone.hidden = false;
    announce("This file no longer exists");
  }),
  on("settings_changed", (settings) => {
    state.settings = textSizePending() ? { ...settings, textSize: state.settings.textSize } : settings;
    applyTextSize();
    publish("settings");
  }),
  on("menu", ({ command }) => runFrom("menu", command)),
  on("drag", ({ over }) => (drop.hidden = !over)),
];

function mount(): void {
  mountShell();
  mountToast();
  mountTabs();
  mountFind();
  mountMenu();
  mountOutline();
  mountLinks();
  mountPrint();
  mountContextMenu();
  mountShortcuts();
  mountScroll((delta) => {
    onReaderScroll(delta);
    markCurrent();
  });
  subscribe("tabs", () => {
    if (!state.active) showEmpty();
  });
  dark.addEventListener("change", redecorate);
}

async function start(): Promise<void> {
  mount();
  await Promise.all(listeners);
  const startup = await api.ready();
  state.platform = startup.platform;
  state.version = startup.version;
  state.settings = startup.settings;
  document.documentElement.dataset.platform = startup.platform;
  applyTextSize();
  startup.documents.forEach(accept);
  const first = findTab(startup.active ?? -1) ?? state.tabs.find((tab) => tab.doc);
  if (first?.doc && !state.active) {
    beginFirstFrame(first.doc);
    activate(first);
  } else if (!first) showEmpty();
  publish("settings");
  void api.mark("text-in-page");
  await attempt(api.painted());
}

void start().catch((error) => {
  console.error(error);
  // Show the window whatever happened; Rust would do so after a second anyway.
  void api.painted();
});
