import { Idiomorph } from "idiomorph";
import { align, pair } from "./align";
import { setDirections } from "./direction";
import { resetSource, sourceOf } from "./sources";
import { markLongWords } from "./tables";

// Live reload. Rust sends the whole document again; this changes only the blocks that differ.
//
// The live page cannot be compared with the new HTML directly: it holds copy buttons, drawn
// diagrams and typeset math. So the previous HTML is compared with the new HTML, and the outcome
// is applied to the live page, whose blocks correspond one to one with the previous HTML.

const POS = "data-sourcepos";
/** Drops source positions from tags (never from text, where `<` is escaped): one inserted line shifts them all. */
const POSITIONS = /(<[a-zA-Z][^\s>]*(?:\s+[^\s=>]+(?:="[^"]*")?)*?) data-sourcepos="[^"]*"/g;

const CONTAINERS = new Set(["DIV", "DETAILS", "BLOCKQUOTE", "UL", "OL", "LI", "SECTION", "DL", "DD", "CENTER"]);

/** What the page adds to the HTML before anything is compared, so that it is the same on both sides. */
function prepare(root: ParentNode, html: string): void {
  setDirections(root, html);
  markLongWords(root);
}

function parse(html: string): DocumentFragment {
  const template = document.createElement("template");
  template.innerHTML = html;
  prepare(template.content, html);
  return template.content;
}

export const signature = (node: Node) =>
  node instanceof Element ? node.outerHTML.replace(POSITIONS, "$1") : `#${node.nodeValue}`;

const isDrawn = (element: Element) => element.matches(".md-math, .md-mermaid");
const isContainer = (element: Element) => CONTAINERS.has(element.tagName) && !element.matches(".md-code, .md-table");

function setAttribute(element: Element, name: string, value: string | null): void {
  if (element.getAttribute(name) === value) return;
  if (value === null) element.removeAttribute(name);
  else element.setAttribute(name, value);
}

/** Moves new line numbers onto a block that is otherwise unchanged. */
function updatePositions(live: Element, next: Element): void {
  if (live.hasAttribute(POS) && live.getAttribute(POS) === next.getAttribute(POS)) return;
  setAttribute(live, POS, next.getAttribute(POS));
  const targets = live.querySelectorAll(`[${POS}]`);
  const sources = next.querySelectorAll(`[${POS}]`);
  if (targets.length !== sources.length) return;
  targets.forEach((target, i) => target.setAttribute(POS, sources[i]!.getAttribute(POS)!));
}

function updateAttributes(live: Element, next: Element): void {
  for (const { name } of [...live.attributes]) {
    // The reader decides what is open; `tabindex` is ours.
    if (name !== "open" && name !== "tabindex" && !next.hasAttribute(name)) live.removeAttribute(name);
  }
  for (const { name, value } of [...next.attributes]) if (name !== "open") setAttribute(live, name, value);
}

/** Math and diagrams: keep the drawing if its source is the same, otherwise mark it for drawing. */
function updateDrawn(live: Element, next: Element): void {
  updateAttributes(live, next);
  if (sourceOf(live) !== sourceOf(next)) resetSource(live, next);
  else updatePositions(live, next);
}

function morph(live: Element, next: Element): void {
  Idiomorph.morph(live, next, {
    morphStyle: "outerHTML",
    restoreFocus: false,
    callbacks: {
      beforeNodeMorphed(from: Node, to: Node) {
        if (!(from instanceof Element) || !(to instanceof Element) || !isDrawn(from) || !isDrawn(to)) return true;
        updateDrawn(from, to);
        return false;
      },
      beforeNodeRemoved: (node: Node) => !(node instanceof Element && node.matches(".copy")),
      beforeAttributeUpdated: (name: string) => name !== "open" && name !== "tabindex",
    },
  });
}

function patchNode(live: Node, previous: Node, next: Node): void {
  if (!(live instanceof Element && previous instanceof Element && next instanceof Element)) {
    live.nodeValue = next.nodeValue;
  } else if (isDrawn(live)) {
    updateDrawn(live, next);
  } else if (isContainer(live) && live.childNodes.length === previous.childNodes.length) {
    updateAttributes(live, next);
    patchChildren(live, previous, next);
  } else {
    morph(live, next);
  }
}

const kind = (node: Node) =>
  node instanceof Element ? `${node.tagName}.${node.classList[0] ?? ""}` : String(node.nodeType);

function patchChildren(parent: Element, previous: ParentNode, next: ParentNode): void {
  const live = [...parent.childNodes];
  const oldNodes = [...previous.childNodes];
  const newNodes = [...next.childNodes];
  const oldText = oldNodes.map(signature);
  const newText = newNodes.map(signature);
  const same = align(oldText, newText);

  let i = 0;
  let j = 0;
  while (i < oldNodes.length || j < newNodes.length) {
    if (j < newNodes.length && same[j] === i) {
      if (live[i] instanceof Element) updatePositions(live[i] as Element, newNodes[j] as Element);
      i++;
      j++;
      continue;
    }
    let newEnd = j;
    while (newEnd < newNodes.length && same[newEnd] === -1) newEnd++;
    const oldEnd = newEnd < newNodes.length ? same[newEnd]! : oldNodes.length;

    const first = i;
    const pairs = pair(
      oldText.slice(i, oldEnd),
      newText.slice(j, newEnd),
      (a, b) => kind(oldNodes[first + a]!) === kind(newNodes[j + b]!),
    );
    const kept = new Set(pairs);
    for (let a = i; a < oldEnd; a++) if (!kept.has(a - first)) live[a]!.remove();
    for (let b = j, at = i; b < newEnd; b++) {
      const partner = pairs[b - j]!;
      if (partner >= 0) {
        at = first + partner + 1;
        patchNode(live[at - 1]!, oldNodes[at - 1]!, newNodes[b]!);
      } else {
        // Before the next old block that is still in place.
        let before = at;
        while (before < live.length && live[before]!.parentNode !== parent) before++;
        parent.insertBefore(document.importNode(newNodes[b]!, true), live[before] ?? null);
      }
    }
    i = oldEnd;
    j = newEnd;
  }
}

export function fill(article: Element, html: string): void {
  article.innerHTML = html;
  prepare(article, html);
}

export function patch(article: Element, previousHtml: string, nextHtml: string): void {
  if (previousHtml === nextHtml) return;
  const previous = parse(previousHtml);
  if (previous.childNodes.length !== article.childNodes.length) return fill(article, nextHtml);
  patchChildren(article, previous, parse(nextHtml));
}
