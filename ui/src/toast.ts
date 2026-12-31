import { h } from "./dom";

const live = h("div", { class: "sr-only", role: "status", "aria-live": "polite" });
const toast = h("div", { id: "toast", hidden: true, "aria-hidden": "true" });
let timer = 0;
let lastAnnouncement = "";
let lastTime = 0;

export const mountToast = () => document.body.append(live, toast);

/** Speaks to screen readers without showing anything. A repeat within a few seconds stays silent. */
export function announce(text: string): void {
  const now = Date.now();
  if (text === lastAnnouncement && now - lastTime < 5000) return;
  lastAnnouncement = text;
  lastTime = now;
  live.textContent = "";
  // A live region is only read out when its text changes after it was emptied.
  setTimeout(() => (live.textContent = text), 50);
}

export function showToast(message: string): void {
  toast.textContent = message;
  toast.hidden = false;
  announce(message);
  clearTimeout(timer);
  timer = window.setTimeout(() => (toast.hidden = true), Math.max(4000, message.length * 80));
}

/** For commands whose rejection means a bug: says so instead of failing silently. */
export async function attempt<T>(work: Promise<T>): Promise<T | undefined> {
  try {
    return await work;
  } catch (error) {
    console.error(error);
    showToast("That did not work. Please try again.");
    return undefined;
  }
}
