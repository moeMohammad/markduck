import { api, type Problem } from "./api";
import { run } from "./commands";
import { accept, mountPage } from "./document";
import { h } from "./dom";
import duck from "./duck.svg?raw";
import { state, subscribe, type Tab } from "./state";
import { announce, attempt } from "./toast";

/** A tab whose file cannot be shown: one sentence and the one thing to do about it. */
export function problemScreen(tab: Tab, problem: Problem): HTMLElement {
  const large = problem.kind === "large";
  const button = h("button", { type: "button", class: "button" }, large ? "Open anyway" : "Retry");
  button.addEventListener("click", async () => {
    button.disabled = true;
    const doc = await attempt(api.reload(tab.id, large));
    button.disabled = false;
    if (!doc) return;
    accept(doc);
    if (doc.problem) announce(doc.problem.message);
  });
  return h("div", { class: "screen" }, h("p", { class: "screen-line", role: "alert" }, problem.message), button);
}

const recentList = h("ul", { class: "recent" });
const offer = h("div", { class: "offer", hidden: true });
let empty: HTMLElement | null = null;

function buildEmpty(): HTMLElement {
  const picture = h("div", { class: "duck", "aria-hidden": "true" });
  // Our own file, bundled at build time.
  picture.innerHTML = duck;
  offer.append(
    h("p", {}, "Show MarkDuck in your file manager’s “Open With” list?"),
    h("div", { class: "offer-buttons" },
      h("button", { type: "button", class: "text-button", onclick: () => answerOffer(true) }, "Add to file manager"),
      h("button", { type: "button", class: "text-button quiet", onclick: () => answerOffer(false) }, "Not now"),
    ),
  );
  return h("div", { class: "screen empty" },
    picture,
    h("p", { class: "screen-line" }, "Drop a Markdown file here"),
    h("button", { type: "button", class: "button", onclick: () => run("open") }, "Open"),
    recentList,
    offer,
  );
}

function answerOffer(accepted: boolean): void {
  offer.hidden = true;
  offered = false;
  void attempt(accepted ? api.setFileManager(true) : api.dismissFileManagerOffer());
}

let offered = false;

function renderEmpty(): void {
  const { recent, fileManager } = state.settings;
  recentList.hidden = !recent.length;
  recentList.replaceChildren(
    ...recent.slice(0, 5).map((file) =>
      h("li", {},
        h("button", { type: "button", title: file.path, onclick: () => void attempt(api.openPaths([file.path])) },
          h("span", { class: "recent-name" }, file.name),
          h("span", { class: "recent-folder" }, shortFolder(file.folder)),
        ),
      ),
    ),
  );
  offer.hidden = !(fileManager?.offer && !fileManager.registered);
  if (!offer.hidden) offered = true;
}

/** The end of a path says more than its beginning. */
export function shortFolder(folder: string): string {
  const separator = folder.includes("\\") ? "\\" : "/";
  const parts = folder.split(separator).filter(Boolean);
  return parts.length > 3 ? `…${separator}${parts.slice(-2).join(separator)}` : folder;
}

export function showEmpty(): void {
  empty ??= buildEmpty();
  renderEmpty();
  mountPage(null, empty);
}

subscribe("settings", () => empty?.isConnected && renderEmpty());
subscribe("tabs", () => {
  // The offer is made once: opening a file instead of answering is an answer.
  if (!offered || !state.active) return;
  offered = false;
  void api.dismissFileManagerOffer().catch(console.error);
});
