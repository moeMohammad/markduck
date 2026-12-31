import { palette } from "./theme-palette";

export const dark = matchMedia("(prefers-color-scheme: dark)");

export type Theme = keyof typeof palette;
export const currentTheme = (): Theme => (dark.matches ? "dark" : "light");
