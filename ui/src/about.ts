import { followHref } from "./links";
import { h } from "./dom";
import { state } from "./state";

const URL = "https://github.com/moeMohammad/markduck";

export function showAbout(): void {
  if (document.querySelector("#about")) return;
  // Links go through the tab they were clicked in. Without one the address can still be copied.
  const link = state.active
    ? h("a", { href: URL, onclick: (event: Event) => {
        event.preventDefault();
        event.stopPropagation();
        void followHref(URL, false);
      } }, URL.replace("https://", ""))
    : h("span", { class: "selectable" }, URL.replace("https://", ""));
  const close = h("button", { type: "submit", class: "button" }, "Close");
  const dialog = h("dialog", { id: "about", "aria-labelledby": "about-name" },
    h("form", { method: "dialog" },
      h("h2", { id: "about-name" }, "MarkDuck"),
      h("p", {}, `Version ${state.version}`),
      h("p", {}, "A quick, quiet Markdown reader."),
      h("p", {}, "Free software under the MIT licence."),
      h("p", {}, link),
      close,
    ),
  );
  dialog.addEventListener("close", () => dialog.remove());
  dialog.addEventListener("click", (event) => event.target === dialog && dialog.close());
  document.body.append(dialog);
  dialog.showModal();
  close.focus();
}
