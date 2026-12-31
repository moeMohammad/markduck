import { runFrom } from "./commands";
import { closeContextMenu, selectAll } from "./contextmenu";
import { closeFind, findOpen, stepMatch } from "./find";
import { keyAction, letter, type KeyAction } from "./keys";
import { closeMenu, menuOpen } from "./menu";
import { outlineOpen, toggleOutline } from "./outline";
import { reader } from "./shell";
import { state } from "./state";
import { goToTab } from "./tabs";

const LINE = 64;
let pendingG = 0;

function scrollBy(action: Extract<KeyAction, { kind: "scroll" }>): void {
  const page = reader.clientHeight;
  if (action.unit === "end") reader.scrollTop = action.delta > 0 ? reader.scrollHeight : 0;
  else reader.scrollTop += action.delta * { line: LINE, half: page / 2, page: page - 48 }[action.unit];
}

/** Closes the topmost thing that is open. */
function escape(): boolean {
  if (closeContextMenu()) return true;
  if (menuOpen()) closeMenu();
  else if (findOpen()) closeFind();
  else if (outlineOpen()) toggleOutline(false);
  else return false;
  return true;
}

function onKeyDown(event: KeyboardEvent): void {
  if (event.defaultPrevented || event.isComposing) return;
  // A dialog is modal: it handles its own keys, and nothing behind it may react.
  const modal = !!document.querySelector("dialog[open]");
  const target = event.target instanceof Element ? event.target : null;
  const typing = !!target?.closest("input, textarea");
  // The webview would also select the outline and the notices.
  const main = state.platform === "macos" ? event.metaKey : event.ctrlKey;
  if (main && !event.altKey && !event.shiftKey && letter(event) === "a" && !typing && !modal) {
    selectAll();
    return event.preventDefault();
  }
  const action = keyAction(event, state.platform, typing);
  const now = performance.now();
  if (action?.kind !== "g") {
    if (!["Shift", "Control", "Alt", "Meta"].includes(event.key)) pendingG = 0;
  }
  if (!action) return;
  if (modal) {
    if (action.kind === "command" || action.kind === "block") event.preventDefault();
    return;
  }

  switch (action.kind) {
    case "escape":
      if (!escape()) return;
      break;
    case "command":
      if (menuOpen()) closeMenu();
      runFrom("keyboard", action.command);
      break;
    case "tab":
      goToTab(action.number);
      break;
    case "match":
      stepMatch(action.delta);
      break;
    case "scroll": {
      // Space and arrows mean something else on a button, in a list or in a box that scrolls.
      const plain = ["ArrowDown", "ArrowUp", " ", "Home", "End", "PageDown", "PageUp"].includes(event.key);
      if (plain && target?.closest("button, summary, #outline, #menu, #strip")) return;
      if (!state.active?.article) return;
      scrollBy(action);
      break;
    }
    case "g":
      if (pendingG && now - pendingG < 800) {
        pendingG = 0;
        reader.scrollTop = 0;
      } else pendingG = now;
      break;
  }
  event.preventDefault();
}

export const mountShortcuts = () => document.addEventListener("keydown", onKeyDown);
