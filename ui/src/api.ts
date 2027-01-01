// The whole surface between the UI and Rust. docs/ipc.md explains it.
// Rust counterpart: src-tauri/src/ipc.rs. Change both together.

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

/** Identifies a tab for the lifetime of the process. Assigned by Rust. */
export type TabId = number;

export interface Heading {
  level: number;
  text: string;
  /** Element id in the HTML, including the `md-` prefix. */
  id: string;
}

/** A place in a document: a source line, and pixels scrolled past its block's top. */
export interface Position {
  line: number;
  offset: number;
}

export interface Problem {
  /** `large` is a question, answered with `reload(tab, true)`. The rest offer Retry. */
  kind: "missing" | "unreadable" | "large";
  /** One sentence, ready to show. */
  message: string;
}

export interface Document {
  tab: TabId;
  /** Absolute path. For display, and as the key for back/forward. */
  path: string;
  name: string;
  /** Path of the parent folder, used to tell same-named tabs apart. */
  folder: string;
  /** Increases with every render of this tab. Ignore anything older. */
  revision: number;
  html: string;
  outline: Heading[];
  title: string | null;
  remoteImages: number;
  remoteAllowed: boolean;
  hasMath: boolean;
  hasMermaid: boolean;
  notices: string[];
  /** Set when there is nothing to show; `html` is then empty. */
  problem: Problem | null;
  /** The file vanished after it was rendered; `html` is the last good content. */
  gone: boolean;
  /** Remembered reading position, if any. */
  position: Position | null;
  /** Heading id (with prefix) asked for by the link that led here. Beats `position`. */
  fragment: string | null;
}

export interface RecentFile {
  path: string;
  name: string;
  folder: string;
}

export interface Settings {
  /** Percent, 100 = 17 px. */
  textSize: number;
  recent: RecentFile[];
  /** Display name of the chosen editor, if one was picked. */
  editor: string | null;
  /** Linux AppImage only; null everywhere else. */
  fileManager: { registered: boolean; offer: boolean } | null;
  /** Null for a copy that cannot be updated from within, such as one built from source. */
  updates: {
    /** MarkDuck looks for updates by itself. */
    automatic: boolean;
    /** `installed`: runs from the next start on. Otherwise `installUpdate` is needed first. */
    next: { version: string; installed: boolean } | null;
  } | null;
}

export interface Startup {
  platform: "macos" | "linux" | "windows";
  version: string;
  settings: Settings;
  documents: Document[];
  /** The tab to show first. */
  active: TabId | null;
}

export type LinkResult =
  /** Scroll to this element id and add a back step. */
  | { kind: "fragment"; id: string }
  /** The tab now holds this document. Add a back step. */
  | { kind: "document"; document: Document }
  /** Handled elsewhere: new tab (an event follows), browser, file manager, or nothing. */
  | { kind: "handled" }
  /** Could not be followed; one sentence to show. */
  | { kind: "failed"; message: string };

export type EditorResult = { kind: "opened" } | { kind: "cancelled" } | { kind: "failed"; message: string };

export type UpdateResult = { kind: "installed" } | { kind: "cancelled" } | { kind: "failed"; message: string };

/** Commands the native macOS menu sends; the same names the ⋯ menu and shortcuts use. */
export type MenuCommand =
  | "open" | "close_tab" | "find" | "print" | "outline" | "reload"
  | "open_in_editor" | "change_editor"
  | "text_larger" | "text_smaller" | "text_reset"
  | "back" | "forward" | "next_tab" | "previous_tab"
  | "clear_recent" | "about";

export const api = {
  /** Call once, after listeners are attached. */
  ready: () => invoke<Startup>("ready"),
  /** The text is in the DOM: Rust may show the window. Call once. Do not wait for
   * requestAnimationFrame first; it may never fire in a hidden window. */
  painted: () => invoke<void>("painted"),
  /** Prints a step when MARKDUCK_TIMING=1. */
  mark: (step: string) => invoke<void>("mark", { step }),

  document: (tab: TabId) => invoke<Document>("document", { tab }),
  openDialog: () => invoke<void>("open_dialog"),
  /** Only paths Rust has handed out before (recent files, open documents) are accepted. */
  openPaths: (paths: string[]) => invoke<void>("open_paths", { paths }),
  /** Back/forward: shows a previously visited path in the tab. */
  navigate: (tab: TabId, path: string) => invoke<Document>("navigate", { tab, path }),
  followLink: (tab: TabId, href: string, newTab: boolean) =>
    invoke<LinkResult>("follow_link", { tab, href, newTab }),
  /** `force` opens a file above the size limit. */
  reload: (tab: TabId, force = false) => invoke<Document>("reload", { tab, force }),
  closeTab: (tab: TabId) => invoke<void>("close_tab", { tab }),
  loadRemoteImages: (tab: TabId) => invoke<Document>("load_remote_images", { tab }),
  /** Tells Rust which tab is showing; sets the window title. */
  activated: (tab: TabId | null) => invoke<void>("activated", { tab }),
  savePosition: (tab: TabId, position: Position) =>
    invoke<void>("save_position", { tab, position }),

  openInEditor: (tab: TabId) => invoke<EditorResult>("open_in_editor", { tab }),
  /** Picks another editor without opening anything. */
  chooseEditor: () => invoke<EditorResult>("choose_editor"),
  print: () => invoke<void>("print"),
  setTextSize: (percent: number) => invoke<void>("set_text_size", { percent }),
  clearRecent: () => invoke<void>("clear_recent"),
  /** AppImage only. */
  setFileManager: (registered: boolean) => invoke<void>("set_file_manager", { registered }),
  dismissFileManagerOffer: () => invoke<void>("dismiss_file_manager_offer"),
  setAutomaticUpdates: (on: boolean) => invoke<void>("set_automatic_updates", { on }),
  /** Downloads and installs the update in `settings.updates.next`. The system asks for a password. */
  installUpdate: () => invoke<UpdateResult>("install_update"),
  /** Quits and starts again with the same files. */
  restart: () => invoke<void>("restart"),
  copyText: (text: string) => invoke<void>("copy_text", { text }),
  /** Closes the window and quits. */
  quit: () => invoke<void>("quit"),
};

export interface Events {
  /** A tab was created. Fetch it with `document(tab)`. */
  document_opened: { tab: TabId; activate: boolean };
  /** An open document changed on disk. Fetch it with `document(tab)` and patch in place. */
  document_updated: { tab: TabId };
  /** The file is gone. Keep the content, show the notice. */
  document_missing: { tab: TabId };
  /** Show this tab, which already exists. */
  tab_activated: { tab: TabId };
  settings_changed: Settings;
  /** macOS menu bar. */
  menu: { command: MenuCommand };
  /** Files are being dragged over the window (Rust handles the drop itself). */
  drag: { over: boolean };
}

export function on<K extends keyof Events>(
  name: K,
  handler: (payload: Events[K]) => void,
): Promise<UnlistenFn> {
  return listen<Events[K]>(name, (event) => handler(event.payload));
}
