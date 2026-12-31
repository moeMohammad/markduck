import { h } from "./dom";

// A picture that cannot be loaded gets the same quiet box as a blocked one. Engines draw a broken
// image instead, and WebKit's does not even show the description.

const images = new WeakMap<Element, HTMLImageElement>();

function placeOf(image: HTMLImageElement): { address: string; name: string } {
  const source = image.currentSrc || image.src;
  if (!source || source.startsWith("data:")) return { address: "", name: "" };
  try {
    const url = new URL(source);
    const path = decodeURIComponent(url.pathname);
    // Local pictures are mdimg://localhost/<tab>/<encoded path>, on Windows http://mdimg.localhost/…
    const local = url.protocol === "mdimg:" || url.hostname === "mdimg.localhost";
    return { address: local ? path.replace(/^\/\d+\//, "") : url.href, name: path.split(/[\\/]/).pop()! };
  } catch {
    return { address: source, name: "" };
  }
}

function replace(image: HTMLImageElement): void {
  const { address, name } = placeOf(image);
  const box = h("span", { class: "md-missing-image", "data-src": address || null }, image.alt.trim() || name || "Image");
  images.set(box, image);
  image.replaceWith(box);
}

export function watchImages(article: HTMLElement): void {
  // On the article, not on the document: pages of background tabs are not in the document.
  article.addEventListener(
    "error",
    (event) => {
      if (event.target instanceof HTMLImageElement) replace(event.target);
    },
    true,
  );
}

/**
 * Runs `change` with the original images in place, because live reload counts on the page having
 * the same nodes as the HTML. Then looks whether a missing one has appeared since.
 */
export function withImages(article: HTMLElement, change: () => void): void {
  const boxes = [...article.querySelectorAll(".md-missing-image")].map((box) => {
    const image = images.get(box)!;
    box.replaceWith(image);
    return { box, image, source: image.src };
  });
  change();
  for (const { box, image, source } of boxes) {
    if (!article.contains(image) || image.src !== source) continue;
    image.replaceWith(box);
    // A second image asks, so that nothing flickers when the answer is still no.
    const probe = new Image();
    probe.onload = () => {
      if (!article.contains(box)) return;
      box.replaceWith(image);
      image.src = source;
    };
    probe.src = source;
  }
}
