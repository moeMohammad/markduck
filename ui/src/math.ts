import katex from "katex";
import "katex/dist/katex.min.css";
import { pause } from "./dom";
import { isTypeset, rememberSource } from "./sources";

function render(element: HTMLElement): void {
  const tex = element.textContent ?? "";
  rememberSource(element, tex);
  try {
    katex.render(tex, element, {
      displayMode: element.classList.contains("md-math-display"),
      throwOnError: false,
      // Shows the source as written, in the text colour, with the reason as a tooltip.
      errorColor: "currentColor",
      trust: false,
      strict: "ignore",
      // A document must not be able to hang the app or cover the page.
      maxSize: 40,
      maxExpand: 1000,
    });
  } catch {
    element.textContent = tex;
  }
}

/** Typesets what is on screen first, then the rest in slices short enough to keep scrolling smooth. */
export async function typeset(article: HTMLElement, cancelled: () => boolean): Promise<void> {
  const waiting = [...article.querySelectorAll<HTMLElement>(".md-math")].filter((element) => !isTypeset(element));
  const near: HTMLElement[] = [];
  const far: HTMLElement[] = [];
  const height = innerHeight;
  for (const element of waiting) {
    const { top } = element.getBoundingClientRect();
    (top > -height && top < 2 * height ? near : far).push(element);
  }
  let started = performance.now();
  for (const element of [...near, ...far]) {
    render(element);
    if (performance.now() - started > 12) {
      await pause();
      if (cancelled()) return;
      started = performance.now();
    }
  }
}
