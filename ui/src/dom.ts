type Child = Node | string | null | undefined | false;
type Props = Record<string, unknown>;

/** Creates an element. `on…` props are listeners, `class` and everything else are attributes. */
export function h<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  props: Props = {},
  ...children: Child[]
): HTMLElementTagNameMap[K] {
  const element = document.createElement(tag);
  for (const [name, value] of Object.entries(props)) {
    if (value === undefined || value === null || value === false) continue;
    if (name.startsWith("on")) element.addEventListener(name.slice(2), value as EventListener);
    else element.setAttribute(name, value === true ? "" : String(value));
  }
  element.append(...children.filter((child): child is Node | string => child != null && child !== false));
  return element;
}

const ICONS = {
  outline: "M3 5h14M3 10h14M3 15h9",
  close: "M5 5l10 10M15 5L5 15",
  check: "M4.5 10.5l3.5 3.5 7.5-8",
  up: "M5 12.5l5-5 5 5",
  down: "M5 7.5l5 5 5-5",
  // Zero-length strokes with round caps are dots.
  more: "M4.5 10h.01M10 10h.01M15.5 10h.01",
} as const;

export function icon(name: keyof typeof ICONS): SVGSVGElement {
  const ns = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(ns, "svg");
  svg.setAttribute("viewBox", "0 0 20 20");
  svg.setAttribute("class", `icon icon-${name}`);
  svg.setAttribute("aria-hidden", "true");
  const path = document.createElementNS(ns, "path");
  path.setAttribute("d", ICONS[name]);
  svg.append(path);
  return svg;
}

export function openAncestors(node: Node): void {
  for (let parent = node.parentElement; parent; parent = parent.parentElement) {
    if (parent instanceof HTMLDetailsElement && !parent.open) parent.open = true;
  }
}

/** Lets the browser paint and handle input. Unlike requestAnimationFrame it also runs in a hidden window. */
export const pause = () => new Promise<void>((resolve) => setTimeout(resolve, 0));
