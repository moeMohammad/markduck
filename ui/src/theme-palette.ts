/** Literal colours for Mermaid, which bakes them into its drawings. Keep in step with tokens.css. */
export const palette = {
  light: {
    bg: "#FDFDFC", text: "#1F1F1E", muted: "#6B6B68", border: "#D6D6D1", surface: "#F5F5F3",
    accent: "#B07D00", accentSoft: "#FBF0CF", line: "#8A8A85", alarm: "#F0C4B4",
    /** Fills for things that differ only in kind: pie slices, branches, sections. */
    series: ["#F4D98B", "#BCD3E8", "#C9DEB8", "#F0C4B4", "#D8C9EA", "#DAD9D3"],
  },
  dark: {
    bg: "#161615", text: "#E4E4E1", muted: "#9A9A95", border: "#454541", surface: "#1F1F1D",
    accent: "#F2B705", accentSoft: "#3A3012", line: "#85857F", alarm: "#6A3B2C",
    series: ["#6B5417", "#2F4A63", "#3B5230", "#6A3B2C", "#4D3C66", "#454541"],
  },
} as const;
