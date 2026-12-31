import { api } from "./api";
import { accept } from "./document";
import { h } from "./dom";
import type { Tab } from "./state";
import { announce, attempt } from "./toast";

export const blockedText = (count: number) =>
  `${count} remote ${count === 1 ? "image" : "images"} blocked`;

/** The quiet line above a document whose remote images were left out. */
export function updateImageNotice(tab: Tab, box: Element): void {
  const { remoteImages, remoteAllowed } = tab.doc!;
  const line = box.querySelector(".notice-images");
  if (!remoteImages || remoteAllowed) return line?.remove();
  const text = blockedText(remoteImages);
  if (line) {
    line.querySelector("span")!.textContent = text;
    return;
  }
  const load = h("button", { type: "button", class: "text-button" }, "Load images");
  load.addEventListener("click", async () => {
    load.disabled = true;
    const doc = await attempt(api.loadRemoteImages(tab.id));
    if (doc) {
      accept(doc);
      announce("Images loaded");
    } else load.disabled = false;
  });
  box.append(h("p", { class: "notice notice-images" }, h("span", {}, text), " · ", load));
}
