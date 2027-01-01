import type { Document, Position, Settings, Startup, TabId } from "./api";
import type { Anchor, Held } from "./scroll";

/** One step of a tab's back/forward history. */
export interface Step {
  path: string;
  /** Where the reader was when they left; null until then. */
  position: Position | null;
}

export interface Tab {
  id: TabId;
  /** Null between `document_opened` and the arrival of the document. */
  doc: Document | null;
  /** Everything that scrolls. Made when the tab is first shown. Detached while another tab is showing, so switching is instant. */
  page: HTMLElement | null;
  article: HTMLElement | null;
  anchor: Anchor | null;
  /** Where the reader was before an update cut the document short. */
  held: Held | null;
  steps: Step[];
  step: number;
  /** Asked to become active before its document arrived. */
  wanted: boolean;
}

export const state = {
  platform: "linux" as Startup["platform"],
  version: "",
  settings: { textSize: 100, recent: [], editor: null, fileManager: null, updates: null } as Settings,
  /** In the order of the strip. */
  tabs: [] as Tab[],
  active: null as Tab | null,
};

export const findTab = (id: TabId) => state.tabs.find((tab) => tab.id === id);

export function newTab(id: TabId): Tab {
  const tab: Tab = {
    id, doc: null, page: null, article: null, anchor: null, held: null, steps: [], step: -1, wanted: false,
  };
  state.tabs.push(tab);
  return tab;
}

type Topic = "tabs" | "document" | "settings";
const listeners: Record<Topic, (() => void)[]> = { tabs: [], document: [], settings: [] };

/** `tabs`: the strip changed. `document`: what the reader shows changed. */
export const subscribe = (topic: Topic, listener: () => void) => void listeners[topic].push(listener);
export const publish = (topic: Topic) => listeners[topic].forEach((listener) => listener());
