import { h } from "./dom";

// The fixed frame of the window. Modules fill in their own part.
export const strip = h("div", { id: "strip", role: "tablist", "aria-label": "Open files", hidden: true });
export const controls = h("div", { id: "controls", role: "toolbar", "aria-label": "Document" });
export const reader = h("main", { id: "reader", tabindex: "-1" });
export const outlinePanel = h("aside", { id: "outline", "aria-label": "Outline", hidden: true });
export const linkTarget = h("div", { id: "link-target", hidden: true, "aria-hidden": "true" });
export const gone = h("p", { id: "gone", hidden: true }, "This file no longer exists");
export const drop = h("div", { id: "drop", hidden: true, "aria-hidden": "true" });

export function mountShell(): void {
  document.body.append(
    strip,
    h("div", { id: "stage" }, controls, reader, outlinePanel, gone, linkTarget),
    drop,
  );
}
