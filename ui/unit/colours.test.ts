import { expect, test } from "vitest";
import { palette } from "../src/theme-palette";
import css from "../src/tokens.css?raw";


const read = (block: string) =>
  Object.fromEntries([...block.matchAll(/--([\w-]+):\s*(#[0-9a-f]{6})/g)].map((match) => [match[1]!, match[2]!]));
const [lightCss, darkCss] = css.split("@media screen and (prefers-color-scheme: dark)");
const light = read(lightCss!);
const themes = { light, dark: { ...light, ...read(darkCss!) } };

function luminance(hex: string): number {
  const [r, g, b] = [1, 3, 5].map((at) => {
    const value = parseInt(hex.slice(at, at + 2), 16) / 255;
    return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r! + 0.7152 * g! + 0.0722 * b!;
}
function contrast(a: string, b: string): number {
  const [low, high] = [luminance(a), luminance(b)].sort((x, y) => x - y);
  return (high! + 0.05) / (low! + 0.05);
}

for (const [name, theme] of Object.entries(themes)) {
  test(`${name}: text meets WCAG AA`, () => {
    for (const text of ["text", "muted"]) {
      for (const background of ["bg", "code-bg", "hover"]) {
        expect(contrast(theme[text]!, theme[background]!), `${text} on ${background}`).toBeGreaterThanOrEqual(4.5);
      }
    }
    for (const hue of ["muted", "amber", "green", "rust", "blue", "violet"]) {
      expect(contrast(theme[`hl-${hue}`]!, theme["code-bg"]!), hue).toBeGreaterThanOrEqual(4.5);
    }
    expect(contrast(theme["hl-green"]!, theme["hl-inserted-bg"]!)).toBeGreaterThanOrEqual(4.5);
    expect(contrast(theme["hl-rust"]!, theme["hl-deleted-bg"]!)).toBeGreaterThanOrEqual(4.5);
    expect(contrast(theme.text!, theme.find!)).toBeGreaterThanOrEqual(4.5);
    expect(contrast("#1f1f1e", theme["find-current"]!)).toBeGreaterThanOrEqual(4.5);
  });

  test(`${name}: accents and lines can be made out`, () => {
    for (const line of ["accent", "line-strong"]) {
      expect(contrast(theme[line]!, theme.bg!), line).toBeGreaterThanOrEqual(3);
    }
  });

  test(`${name}: diagrams use the same colours`, () => {
    const colours = palette[name as "light" | "dark"];
    expect(colours.bg.toLowerCase()).toBe(theme.bg);
    expect(colours.text.toLowerCase()).toBe(theme.text);
    expect(colours.surface.toLowerCase()).toBe(theme["code-bg"]);
    expect(colours.accent.toLowerCase()).toBe(theme.accent);
    expect(colours.line.toLowerCase()).toBe(theme["line-strong"]);
    for (const fill of [colours.accentSoft, colours.alarm, colours.border, ...colours.series]) {
      expect(contrast(colours.text, fill), fill).toBeGreaterThanOrEqual(4.5);
    }
  });
}
