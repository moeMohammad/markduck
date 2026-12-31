import { api } from "./api";
import { redecorate } from "./document";
import { state } from "./state";
import { attempt } from "./toast";

let opened: HTMLDetailsElement[] = [];

function expand(): void {
  const closed = state.active?.article?.querySelectorAll<HTMLDetailsElement>("details:not([open])") ?? [];
  for (const details of closed) {
    details.open = true;
    opened.push(details);
  }
}

function restore(): void {
  for (const details of opened) details.open = false;
  opened = [];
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
