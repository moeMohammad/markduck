export const dark = matchMedia("(prefers-color-scheme: dark)");

/** Literal colours for Mermaid, which bakes them into its drawings. Keep in step with tokens.css. */
export const palette = {
  light: {
    bg: "#FDFDFC", text: "#1F1F1E", muted: "#6B6B68", border: "#D6D6D1", surface: "#F5F5F3",
    accent: "#B07D00", accentSoft: "#FBF0CF", line: "#8A8A85",
  },
  dark: {
    bg: "#161615", text: "#E4E4E1", muted: "#9A9A95", border: "#454541", surface: "#1F1F1D",
    accent: "#F2B705", accentSoft: "#3A3012", line: "#85857F",
  },
} as const;

export type Theme = keyof typeof palette;
export const currentTheme = (): Theme => (dark.matches ? "dark" : "light");
