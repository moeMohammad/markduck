// Math and diagrams replace their source text with a drawing. This remembers the source, so
// live reload can tell whether a drawing is still right.

const texts = new WeakMap<Element, string>();

export function sourceOf(element: Element): string {
  if (element.matches(".md-mermaid")) return element.querySelector("pre")?.textContent ?? "";
  return texts.get(element) ?? element.textContent ?? "";
}

/** Called just before math is replaced by its drawing. */
export const rememberSource = (element: Element, text: string) => void texts.set(element, text);
export const isTypeset = (element: Element) => texts.has(element);

/** Gives an element the source of `next`. A diagram keeps its old drawing until the new one is ready. */
export function resetSource(element: Element, next: Element): void {
  if (element.matches(".md-mermaid")) {
    const source = next.querySelector("pre");
    if (source) element.querySelector("pre")?.replaceWith(document.importNode(source, true));
    return;
  }
  texts.delete(element);
  element.replaceChildren(...[...next.childNodes].map((node) => document.importNode(node, true)));
}
