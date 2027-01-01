import { api } from "./api";
import { isAvailable, run, type Command } from "./commands";
import { h, icon } from "./dom";
import { findOpen } from "./find";
import { shortcutText } from "./keys";
import { hasOutline, outlineOpen, toggleOutline } from "./outline";
import { controls, reader } from "./shell";
import { state, subscribe } from "./state";
import { installUpdate } from "./updates";
import { attempt } from "./toast";

const outlineButton = h("button", { type: "button", class: "icon-button", "aria-controls": "outline" }, icon("outline"));
const menuButton = h("button",
  { type: "button", class: "icon-button", "aria-label": "Menu", "aria-haspopup": "menu", "aria-expanded": "false" },
  icon("more"),
);
const menu = h("div", { id: "menu", role: "menu", "aria-label": "Menu", hidden: true });

export const menuOpen = () => !menu.hidden;

function item(label: string, command: Command): HTMLElement {
  const button = h("button", { type: "button", role: "menuitem", tabindex: "-1" },
    h("span", {}, label),
    h("kbd", { "aria-hidden": "true" }, shortcutText(command, state.platform)),
  );
  if (!isAvailable(command)) button.setAttribute("aria-disabled", "true");
  button.addEventListener("click", () => {
    if (button.hasAttribute("aria-disabled")) return;
    closeMenu();
    run(command);
  });
  return button;
}

function textSizeRow(): HTMLElement {
  const small = (label: string, text: string, command: Command) =>
    h("button", { type: "button", role: "menuitem", tabindex: "-1", "aria-label": label,
      title: `${label} (${shortcutText(command, state.platform)})`, onclick: () => run(command) }, text);
  const reset = small("Reset text size", `${state.settings.textSize}%`, "text_reset");
  reset.className = "text-size-value";
  return h("div", { class: "text-size", role: "group", "aria-label": "Text size" },
    h("span", { "aria-hidden": "true" }, "Text size"),
    small("Smaller text", "−", "text_smaller"), reset, small("Larger text", "+", "text_larger"),
  );
}

function fileManagerItem(): HTMLElement | null {
  const { fileManager } = state.settings;
  if (!fileManager) return null;
  const { registered } = fileManager;
  const button = h("button", { type: "button", role: "menuitem", tabindex: "-1" },
    registered ? "Remove from file manager" : "Add to file manager");
  button.addEventListener("click", () => {
    closeMenu();
    void attempt(api.setFileManager(!registered));
  });
  return button;
}

/** Waits at the top of the menu and never interrupts reading. */
function updateItem(): HTMLElement | null {
  const next = state.settings.updates?.next;
  if (!next) return null;
  const label = next.installed ? `Restart to use version ${next.version}` : `Install version ${next.version}`;
  return h("button", { type: "button", role: "menuitem", tabindex: "-1", class: "update", onclick: () => {
    closeMenu();
    void (next.installed ? attempt(api.restart()) : installUpdate(next.version));
  } }, label);
}

function automaticUpdatesItem(): HTMLElement | null {
  const { updates } = state.settings;
  if (!updates) return null;
  const { automatic } = updates;
  return h("button", { type: "button", role: "menuitemcheckbox", tabindex: "-1", "aria-checked": String(automatic),
    onclick: () => {
      closeMenu();
      void attempt(api.setAutomaticUpdates(!automatic));
    } }, h("span", {}, "Update automatically"), automatic && icon("check"));
}

const separator = () => h("div", { role: "separator" });

function build(): void {
  menu.replaceChildren(
    ...[
      updateItem(),
      updateItem() && separator(),
      item("Open", "open"),
      item("Find", "find"),
      item("Print", "print"),
      separator(),
      item("Open in editor", "open_in_editor"),
      item("Change editor", "change_editor"),
      separator(),
      textSizeRow(),
      separator(),
      item("Clear recent files", "clear_recent"),
      fileManagerItem(),
      automaticUpdatesItem(),
      item("About", "about"),
    ].filter((node) => node !== null),
  );
}

const items = () => [...menu.querySelectorAll<HTMLElement>('[role^="menuitem"]')];

function openMenu(): void {
  build();
  menu.hidden = false;
  menuButton.setAttribute("aria-expanded", "true");
  menuButton.title = ""; // The tooltip would lie on top of the menu.
  update();
  items()[0]?.focus();
}

export function closeMenu(): void {
  if (!menuOpen()) return;
  const inside = menu.contains(document.activeElement);
  menu.hidden = true;
  menuButton.setAttribute("aria-expanded", "false");
  menuButton.title = "Menu";
  // Back to the text, so keys scroll again. Focus on ⋯ would also keep it from fading.
  if (inside) reader.focus({ preventScroll: true });
  update();
}

/** Arrow keys, Home, End and first letters, for any element with menu items in it. */
export function menuKeys(event: KeyboardEvent, list: HTMLElement[], close: () => void): void {
  if (event.ctrlKey || event.metaKey || event.altKey) return;
  const at = list.indexOf(document.activeElement as HTMLElement);
  const moves: Record<string, number> = {
    ArrowDown: at + 1, ArrowRight: at + 1, ArrowUp: at - 1, ArrowLeft: at - 1, Home: 0, End: -1,
  };
  if (event.key in moves) list.at(moves[event.key]! % list.length)?.focus();
  else if (event.key === "Tab") close();
  else if (event.key.length === 1 && event.key !== " ") {
    const char = event.key.toLowerCase();
    [...list.slice(at + 1), ...list.slice(0, at + 1)].find((entry) => entry.textContent!.toLowerCase().startsWith(char))?.focus();
  } else return;
  event.preventDefault();
  event.stopPropagation();
}

// ---- The two floating buttons fade while reading on, and return when they may be wanted.

let away = false;
let pointerNear = false;

function update(): void {
  const forced = menuOpen() || findOpen() || outlineOpen() || pointerNear || reader.scrollTop <= 4;
  controls.classList.toggle("is-away", away && !forced);
  const waiting = !!state.settings.updates?.next;
  menuButton.classList.toggle("has-update", waiting);
  menuButton.setAttribute("aria-label", waiting ? "Menu, update available" : "Menu");
  outlineButton.hidden = !hasOutline();
  const open = outlineOpen();
  outlineButton.setAttribute("aria-expanded", String(open));
  outlineButton.setAttribute("aria-label", open ? "Close outline" : "Outline");
  outlineButton.title = `Outline (${shortcutText("outline", state.platform)})`;
}

let travelled = 0;

export function onReaderScroll(delta: number): void {
  // Small jitters in the other direction do not count.
  travelled = Math.sign(delta) === Math.sign(travelled) ? travelled + delta : delta;
  if (travelled > 12) away = true;
  else if (travelled < -12) away = false;
  update();
}

export function mountMenu(): void {
  controls.append(outlineButton, menuButton, menu);
  menuButton.title = "Menu";
  outlineButton.addEventListener("click", () => toggleOutline());
  menuButton.addEventListener("click", () => (menuOpen() ? closeMenu() : openMenu()));
  menu.addEventListener("keydown", (event) => menuKeys(event, items(), closeMenu));
  document.addEventListener("pointerdown", (event) => {
    if (menuOpen() && !menu.contains(event.target as Node) && !menuButton.contains(event.target as Node)) closeMenu();
  });
  addEventListener("blur", closeMenu);
  document.addEventListener("pointermove", (event) => {
    const near = event.clientY < 96;
    if (near === pointerNear) return;
    pointerNear = near;
    update();
  }, { passive: true });
  subscribe("document", update);
  subscribe("settings", () => {
    update();
    const value = menu.querySelector(".text-size-value");
    if (value) value.textContent = `${state.settings.textSize}%`;
  });
}
