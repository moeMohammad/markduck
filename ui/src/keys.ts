import type { MenuCommand } from "./api";

export type Platform = "macos" | "linux" | "windows";

export interface KeyPress {
  key: string;
  code: string;
  ctrlKey: boolean;
  metaKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
}

export type KeyAction =
  | { kind: "command"; command: MenuCommand }
  | { kind: "tab"; number: number }
  | { kind: "match"; delta: 1 | -1 }
  /** In lines, half pages, pages, or to an end of the document. */
  | { kind: "scroll"; unit: "line" | "half" | "page" | "end"; delta: 1 | -1 }
  | { kind: "g" }
  | { kind: "escape" }
  /** Something the webview would do on its own and must not. */
  | { kind: "block" };

/** The letter on the key. On layouts without Latin letters, the one at that place on a US keyboard. */
export function letter(event: KeyPress): string {
  if (/^Key[A-Z]$/.test(event.code) && !/^[\x20-\x7e]$/.test(event.key)) return event.code.slice(3).toLowerCase();
  return event.key.length === 1 ? event.key.toLowerCase() : "";
}

const MODIFIED: Record<string, MenuCommand> = {
  o: "open", w: "close_tab", f: "find", p: "print", e: "open_in_editor", r: "reload",
};

/** Browser shortcuts that make no sense here: save, view source, downloads, history, bookmarks. */
const UNWANTED = new Set(["s", "u", "j", "h", "d", "g", "n", "t", "k", "l"]);

export function keyAction(event: KeyPress, platform: Platform, typing: boolean): KeyAction | null {
  const mac = platform === "macos";
  const { key, code } = event;
  const command = (command: MenuCommand): KeyAction => ({ kind: "command", command });

  if (key === "Escape") return { kind: "escape" };
  // With Shift, WebKitGTK on X11 calls this key "Unidentified".
  if ((key === "Tab" || code === "Tab") && event.ctrlKey && !event.altKey && !event.metaKey) {
    return command(event.shiftKey ? "previous_tab" : "next_tab");
  }

  const main = mac ? event.metaKey && !event.ctrlKey : event.ctrlKey && !event.metaKey;
  // AltGr reports itself as Ctrl+Alt on Windows; it types characters and is not a shortcut.
  if (main && !event.altKey) {
    if (key === "+" || key === "=" || code === "NumpadAdd") return command("text_larger");
    if (key === "-" || key === "_" || code === "NumpadSubtract") return command("text_smaller");
    if (key === "0" || code === "Digit0" || code === "Numpad0") return command("text_reset");
    const digit = /^(?:Digit|Numpad)([1-9])$/.exec(code);
    if (digit && !event.shiftKey) return { kind: "tab", number: Number(digit[1]) };
    if (mac && (key === "[" || code === "BracketLeft")) return command("back");
    if (mac && (key === "]" || code === "BracketRight")) return command("forward");
    const char = letter(event);
    if (event.shiftKey) {
      if (char === "o") return command("outline");
      return "rwpsjnt".includes(char) && char ? { kind: "block" } : null;
    }
    if (MODIFIED[char]) return command(MODIFIED[char]);
    // On macOS these belong to the menu bar and the system (hide, minimize).
    return !mac && UNWANTED.has(char) ? { kind: "block" } : null;
  }

  if (!mac && event.altKey && !event.ctrlKey && !event.metaKey) {
    if (key === "ArrowLeft") return command("back");
    if (key === "ArrowRight") return command("forward");
    return null;
  }
  if (key === "BrowserBack") return command("back");
  if (key === "BrowserForward") return command("forward");
  if (key === "F5") return command("reload");
  if (key === "F3") return { kind: "match", delta: event.shiftKey ? -1 : 1 };
  if (key === "F7") return { kind: "block" };

  if (typing || event.ctrlKey || event.metaKey || event.altKey) return null;
  const scroll = (unit: "line" | "half" | "page" | "end", delta: 1 | -1): KeyAction => ({ kind: "scroll", unit, delta });
  switch (key) {
    case "ArrowDown": return scroll("line", 1);
    case "ArrowUp": return scroll("line", -1);
    case "PageDown": return scroll("page", 1);
    case "PageUp": return scroll("page", -1);
    case "End": return scroll("end", 1);
    case "Home": return scroll("end", -1);
    case " ": return scroll("page", event.shiftKey ? -1 : 1);
    case "/": return command("find");
  }
  const delta = event.shiftKey ? -1 : 1;
  switch (letter(event)) {
    case "j": return event.shiftKey ? null : scroll("line", 1);
    case "k": return event.shiftKey ? null : scroll("line", -1);
    case "d": return event.shiftKey ? null : scroll("half", 1);
    case "u": return event.shiftKey ? null : scroll("half", -1);
    case "g": return event.shiftKey ? scroll("end", 1) : { kind: "g" };
    case "n": return { kind: "match", delta };
  }
  return null;
}

const KEYS: Partial<Record<MenuCommand, string>> = {
  open: "O", find: "F", print: "P", open_in_editor: "E", text_larger: "+", text_smaller: "−", text_reset: "0",
  outline: "Shift+O", close_tab: "W", reload: "R",
};

export function shortcutText(command: MenuCommand, platform: Platform): string {
  const keys = KEYS[command];
  if (!keys) return "";
  if (platform !== "macos") return `Ctrl+${keys}`;
  return keys.startsWith("Shift+") ? `⇧⌘${keys.slice(6)}` : `⌘${keys}`;
}
