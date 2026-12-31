import { api } from "./api";
import { publish, state } from "./state";
import { announce, attempt } from "./toast";

const SIZES = [70, 80, 90, 100, 110, 125, 150, 175, 200, 250];
let timer = 0;

export function applyTextSize(): void {
  document.documentElement.style.setProperty("--text-size", String(state.settings.textSize / 100));
}

/** Settings from Rust may still carry the size from before a change that is on its way there. */
export const textSizePending = () => timer !== 0;

function set(percent: number): void {
  if (percent === state.settings.textSize) return;
  state.settings.textSize = percent;
  applyTextSize();
  publish("settings");
  announce(`Text size ${percent}%`);
  clearTimeout(timer);
  timer = window.setTimeout(() => {
    timer = 0;
    void attempt(api.setTextSize(percent));
  }, 150);
}

export const largerText = () => set(SIZES.find((size) => size > state.settings.textSize) ?? SIZES.at(-1)!);
export const smallerText = () => set(SIZES.findLast((size) => size < state.settings.textSize) ?? SIZES[0]!);
export const resetText = () => set(100);
