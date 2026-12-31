import { api } from "./api";
import { redecorate } from "./document";
import { state } from "./state";
import { attempt } from "./toast";

let opened: HTMLDetailsElement[] = [];
let fitted: HTMLElement[] = [];

/** A4 between the margins of print.css, and the text size there, both in CSS pixels. */
const PAPER = 672;
const PAPER_TEXT = 14.67;
const SMALLEST = 0.7;

/** Paper does not scroll: tables that are too wide for it get smaller, and only then break words. */
function fitTables(article: HTMLElement): void {
  const tables = [...article.querySelectorAll<HTMLElement>(".md-table > table")];
  if (!tables.length) return;
  const scale = PAPER_TEXT / parseFloat(getComputedStyle(article).fontSize);
  for (const table of tables) table.style.width = "min-content";
  const left = article.getBoundingClientRect().left;
  const needed = tables.map((table) => {
    const box = table.getBoundingClientRect();
    return (box.width * scale) / (PAPER - Math.max(0, table.parentElement!.getBoundingClientRect().left - left) * scale);
  });
  tables.forEach((table, i) => {
    table.removeAttribute("style");
    if (needed[i]! <= 1) return;
    table.style.setProperty("--shrink", String(Math.max(SMALLEST, 1 / needed[i]!).toFixed(3)));
    table.classList.toggle("is-too-wide", needed[i]! > 1 / SMALLEST);
    fitted.push(table);
  });
}

function expand(): void {
  const article = state.active?.article;
  const closed = article?.querySelectorAll<HTMLDetailsElement>("details:not([open])") ?? [];
  for (const details of closed) {
    details.open = true;
    opened.push(details);
  }
  // `beforeprint` comes a second time after our own command.
  if (article && !fitted.length) fitTables(article);
}

function restore(): void {
  for (const details of opened) details.open = false;
  opened = [];
  for (const table of fitted) {
    table.removeAttribute("style");
    table.classList.remove("is-too-wide");
    if (!table.classList.length) table.removeAttribute("class");
  }
  fitted = [];
}

/**
 * Everything must be on the page before the system asks for it: `beforeprint` cannot wait for a
 * diagram. Colours need no work here, the dark palette applies to screens only.
 */
export async function print(): Promise<void> {
  const tab = state.active;
  const { article, doc } = tab ?? {};
  if (!article || !doc) return;
  if (doc.hasMath) await import("./math").then((math) => math.typeset(article, () => false)).catch(console.error);
  if (doc.hasMermaid) {
    await import("./mermaid").then((mermaid) => mermaid.drawForPrint(article, doc.remoteAllowed)).catch(console.error);
  }
  if (tab !== state.active) return;
  expand();
  let finished = false;
  const finish = () => {
    if (finished) return;
    finished = true;
    restore();
    redecorate();
  };
  addEventListener("afterprint", finish, { once: true });
  await attempt(api.print());
  // Not every webview reports the end of printing, and some return from `print` while the dialog is
  // still open. The next input means the reader is back; the delay lets a long print job finish.
  const back = () => {
    removeEventListener("keydown", back);
    removeEventListener("pointerdown", back);
    setTimeout(finish, 3000);
  };
  addEventListener("keydown", back);
  addEventListener("pointerdown", back);
}

export function mountPrint(): void {
  // Also covers printing that did not start with our own command.
  addEventListener("beforeprint", expand);
  addEventListener("afterprint", restore);
}
