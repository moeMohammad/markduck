import { api } from "./api";
import { h } from "./dom";
import { announce, attempt } from "./toast";

export function addCopyButtons(article: HTMLElement): void {
  for (const block of article.querySelectorAll(".md-code")) {
    if (!block.querySelector(":scope > .copy")) {
      block.append(h("button", { type: "button", class: "copy", "aria-label": "Copy code" }, "Copy"));
    }
  }
}

/** One listener for all buttons, so live reload can move them around freely. */
export async function copyFrom(button: HTMLElement): Promise<void> {
  const code = button.parentElement?.querySelector("pre")?.textContent ?? "";
  if ((await attempt(api.copyText(code.replace(/\n$/, "")).then(() => true))) !== true) return;
  button.textContent = "Copied";
  announce("Copied");
  setTimeout(() => (button.textContent = "Copy"), 1500);
}
