import { api } from "./api";
import { copyFrom } from "./copy";
import { goToDocument, goToHeading } from "./history";
import { flushPosition } from "./scroll";
import { linkTarget } from "./shell";
import { state } from "./state";
import { attempt, showToast } from "./toast";

/** Works for HTML links and for links inside diagrams, which are SVG. */
export function linkAt(target: EventTarget | null): { element: Element; href: string } | null {
  const element = target instanceof Element ? target.closest("a, area") : null;
  const href = element?.getAttribute("href") ?? element?.getAttributeNS("http://www.w3.org/1999/xlink", "href");
  return element && href != null ? { element, href } : null;
}

export async function followHref(href: string, newTab: boolean): Promise<void> {
  const tab = state.active;
  if (!tab) return;
  // Rust may switch the tab to another file, after which this position would belong to the wrong one.
  await flushPosition();
  const result = await attempt(api.followLink(tab.id, href, newTab));
  if (!result) return;
  if (result.kind === "failed") showToast(result.message);
  else if (result.kind === "document") goToDocument(tab, result.document);
  else if (result.kind === "fragment" && tab === state.active) goToHeading(result.id);
}

/**
 * The destination as it really is. Web addresses are normalized by the URL parser, which turns
 * look-alike letters into `xn--…`; anything else has invisible and direction-changing characters escaped.
 */
export function destination(href: string): string {
  if (/^(https?|mailto):/i.test(href.trim())) {
    try {
      return new URL(href).href;
    } catch {
      // Not a valid address; show it as written.
    }
  }
  return href.replace(/[\p{Cc}\p{Cf}\u2028\u2029]/gu, (char) => encodeURIComponent(char));
}

function onHover(event: Event): void {
  const target = event.type === "mouseout" || event.type === "focusout" ? (event as MouseEvent).relatedTarget : event.target;
  const link = linkAt(target);
  const blocked = target instanceof Element ? target.closest<HTMLElement>(".md-remote-image")?.dataset.src : undefined;
  const text = link ? destination(link.href) : blocked ? destination(blocked) : "";
  linkTarget.hidden = !text;
  if (text) linkTarget.textContent = text;
}

export function mountLinks(): void {
  // The one place links are handled. The page itself must never navigate.
  document.addEventListener("click", (event) => {
    const link = linkAt(event.target);
    if (link) {
      event.preventDefault();
      const newTab = state.platform === "macos" ? event.metaKey : event.ctrlKey;
      void followHref(link.href, newTab);
      return;
    }
    const copy = event.target instanceof Element && event.target.closest<HTMLElement>(".copy");
    if (copy) void copyFrom(copy);
  });
  document.addEventListener("auxclick", (event) => {
    const link = linkAt(event.target);
    if (!link) return;
    event.preventDefault();
    if (event.button === 1) void followHref(link.href, true);
  });
  // Stops autoscroll from starting on a middle click, which would swallow the click in some webviews.
  document.addEventListener("mousedown", (event) => {
    if (event.button === 1 && linkAt(event.target)) event.preventDefault();
  });
  document.addEventListener("dragstart", (event) => event.preventDefault());
  document.addEventListener("submit", (event) => {
    if (!(event.target instanceof HTMLFormElement && event.target.method === "dialog")) event.preventDefault();
  });
  for (const type of ["mouseover", "mouseout", "focusin", "focusout"]) document.addEventListener(type, onHover);
}
