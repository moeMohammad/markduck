import type { Document } from "./api";
import { pause } from "./dom";
import { reader } from "./shell";
import { state } from "./state";

// The first frame decides how fast the app feels. Two things that slow it down can wait for the
// second one: laying out what is below the window, and the layer in which WebKitGTK scrolls.

let first: Promise<void> | null = null;

export function beginFirstFrame(doc: Document): void {
  const names: string[] = [];
  if (!doc.position && !doc.fragment) names.push("is-cut");
  // Elsewhere the scrollbar may take up space, and the text would jump when it appears.
  if (state.platform === "linux") names.push("is-still");
  reader.classList.add(...names);
  first = new Promise<void>((resolve) => {
    const finish = () => {
      reader.classList.remove(...names);
      first = null;
      resolve();
    };
    requestAnimationFrame(() => requestAnimationFrame(finish));
    // A hidden window may never get a frame.
    setTimeout(finish, 400);
  });
}

/** For work that must not delay the text. Later in the life of the page it only waits for a moment. */
export const afterFirstFrame = () => first ?? pause();
