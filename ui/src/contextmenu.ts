import { api } from "./api";
import { h } from "./dom";
import { followHref, linkAt } from "./links";
import { menuKeys } from "./menu";
import { reader } from "./shell";
import { state } from "./state";
import { attempt } from "./toast";

let menu: HTMLElement | null = null;

export function closeContextMenu(): boolean {
  if (!menu) return false;
  menu.remove();
  menu = null;
  reader.focus({ preventScroll: true });
  return true;
}

function copySelection(): void {
  // Keeps the formatting for word processors where the webview allows it.
  if (!document.execCommand("copy")) void attempt(api.copyText(getSelection()?.toString() ?? ""));
}

export function selectAll(): void {
  const { article } = state.active ?? {};
  if (article) getSelection()?.selectAllChildren(article);
}

function open(event: MouseEvent): void {
  closeContextMenu();
  const link = linkAt(event.target);
  const selected = !getSelection()?.isCollapsed;
  const inText = state.active?.article?.contains(event.target as Node);
  const entries: [string, () => void][] = [];
  if (link) {
    entries.push(
      ["Open link", () => void followHref(link.href, false)],
      ["Copy link address", () => void attempt(api.copyText(link.href))],
    );
    // Only files open in tabs; everything else would go to the browser either way.
    if (!/^(#|[a-z][a-z0-9+.-]*:)/i.test(link.href)) entries.splice(1, 0, ["Open link in new tab", () => void followHref(link.href, true)]);
  }
  if (selected) entries.push(["Copy", copySelection]);
  if (inText) entries.push(["Select all", selectAll]);
  if (!entries.length) return;

  menu = h("div", { class: "context-menu", role: "menu" },
    ...entries.map(([label, action]) =>
      h("button", {
        type: "button", role: "menuitem", tabindex: "-1",
        // Keeps the selection that "Copy" is about.
        onmousedown: (down: Event) => down.preventDefault(),
        onclick: () => {
          closeContextMenu();
          action();
        },
      }, label),
    ),
  );
  document.body.append(menu);
  const { width, height } = menu.getBoundingClientRect();
  const byKeyboard = event.button !== 2 && event.clientX === 0 && event.clientY === 0;
  const box = byKeyboard ? (event.target as Element).getBoundingClientRect() : null;
  const x = box ? box.left : event.clientX;
  const y = box ? box.bottom : event.clientY;
  menu.style.left = `${Math.max(4, Math.min(x, innerWidth - width - 4))}px`;
  menu.style.top = `${Math.max(4, y + height > innerHeight - 4 ? y - height : y)}px`;
  menu.querySelector("button")!.focus({ preventScroll: true });
  menu.addEventListener("keydown", (key) => menuKeys(key, [...menu!.querySelectorAll("button")], closeContextMenu));
}

export function mountContextMenu(): void {
  document.addEventListener("contextmenu", (event) => {
    // The system's own menu is right for typing (paste, spelling). Elsewhere it offers Reload and Back.
    if (event.target instanceof HTMLInputElement) return;
    if (import.meta.env.DEV && event.shiftKey) return;
    event.preventDefault();
    open(event);
  });
  document.addEventListener("pointerdown", (event) => {
    if (menu && !menu.contains(event.target as Node)) closeContextMenu();
  });
  addEventListener("blur", closeContextMenu);
  addEventListener("resize", closeContextMenu);
  reader.addEventListener("scroll", closeContextMenu, { passive: true });
}
