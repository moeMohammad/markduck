import mermaid from "mermaid";
import { h, pause } from "./dom";
import { sourceOf } from "./sources";
import { currentTheme, type Theme } from "./theme";
import { palette } from "./theme-palette";

const FONT = 'system-ui, -apple-system, "Segoe UI", sans-serif';

/** What each diagram currently shows, so an unchanged one is never drawn twice. */
const drawn = new WeakMap<Element, string>();
let count = 0;

function configure(theme: Theme): void {
  const c = palette[theme];
  const all = <T>(value: T) => new Array<T>(12).fill(value);
  const series = [...c.series, ...c.series];
  mermaid.initialize({
    startOnLoad: false,
    securityLevel: "strict",
    imageLabels: false,
    suppressErrorRendering: true,
    maxTextSize: 50_000,
    maxEdges: 500,
    // Directives inside a diagram may not change these. The looks belong to the reader's theme.
    secure: [
      "secure", "securityLevel", "startOnLoad", "maxTextSize", "maxEdges", "suppressErrorRendering",
      "imageLabels", "theme", "themeVariables", "themeCSS", "darkMode", "fontFamily", "altFontFamily",
    ],
    theme: "base",
    darkMode: theme === "dark",
    fontFamily: FONT,
    // As wide as the column. The default is made for a whole screen and shrinks to dust here.
    gantt: { useWidth: 640 },
    themeVariables: {
      darkMode: theme === "dark",
      fontFamily: FONT,
      fontSize: "15px",
      background: c.bg,
      primaryColor: c.surface,
      primaryTextColor: c.text,
      primaryBorderColor: c.line,
      secondaryColor: c.accentSoft,
      secondaryTextColor: c.text,
      secondaryBorderColor: c.accent,
      tertiaryColor: c.bg,
      tertiaryTextColor: c.text,
      tertiaryBorderColor: c.border,
      lineColor: c.line,
      textColor: c.text,
      titleColor: c.text,
      edgeLabelBackground: c.bg,
      clusterBkg: c.bg,
      clusterBorder: c.border,
      noteBkgColor: c.accentSoft,
      noteTextColor: c.text,
      noteBorderColor: c.accent,
      seriesColorArray: series,
      plotColorArray: series,
      cScale: series,
      cScaleInv: all(c.line),
      cScaleLabel: all(c.text),
      git: series.slice(0, 8),
      gitInv: all(c.text).slice(0, 8),
      gitBranchLabel: all(c.text).slice(0, 8),
      pieStrokeColor: c.bg,
      pieOuterStrokeColor: c.bg,
      pieSectionTextColor: c.text,
      pieOpacity: 1,
      sectionBkgColor: c.surface,
      sectionBkgColor2: c.surface,
      altSectionBkgColor: c.bg,
      gridColor: c.border,
      critBkgColor: c.alarm,
      critBorderColor: c.line,
      critTextColor: c.text,
      doneTaskBkgColor: c.border,
      doneTaskBorderColor: c.line,
      activeTaskBkgColor: c.accentSoft,
      activeTaskBorderColor: c.accent,
      todayLineColor: c.accent,
      rowOdd: c.bg,
      rowEven: c.surface,
      erMarkerFill: c.bg,
    },
  });
}

const LOCAL_URL = /^\s*(#|data:image\/(png|jpeg|gif|webp);)/i;

/** Mermaid sanitizes its output. Check again that showing it cannot contact a server or run code. */
function unsafe(svg: SVGSVGElement): boolean {
  const styles = (text: string) =>
    /@import|expression\(/i.test(text) ||
    [...text.matchAll(/url\(\s*["']?([^"')]*)/gi)].some(([, url]) => !LOCAL_URL.test(url!));
  for (const element of [svg, ...svg.querySelectorAll("*")]) {
    const name = element.localName.toLowerCase();
    if (/^(script|iframe|object|embed|link|base|form)$/.test(name)) return true;
    if (name === "style" && styles(element.textContent ?? "")) return true;
    for (const attribute of element.attributes) {
      const key = attribute.localName.toLowerCase();
      if (key.startsWith("on")) return true;
      // Links are fine: clicks go through Rust. Anything else with an address loads by itself.
      if (/^(href|src|srcset|poster|data)$/.test(key) && name !== "a" && !LOCAL_URL.test(attribute.value)) return true;
      if (styles(attribute.value)) return true;
    }
  }
  return false;
}

async function render(source: string, remoteAllowed: boolean): Promise<SVGSVGElement> {
  const { svg } = await mermaid.render(`diagram-${++count}`, source);
  const root = new DOMParser().parseFromString(svg, "image/svg+xml").documentElement;
  if (!(root instanceof SVGSVGElement)) throw new Error("The diagram could not be drawn.");
  if (!remoteAllowed && unsafe(root)) throw new Error("It refers to a remote address.");
  if (!root.hasAttribute("aria-labelledby")) root.setAttribute("aria-label", "Diagram");
  root.setAttribute("role", "img");
  return document.importNode(root, true);
}

/** The first line of the reason is the useful one; the rest repeats the source. */
function reason(error: unknown): string {
  const text = error instanceof Error ? error.message : String(error);
  const line = text.split("\n")[0]!.trim().slice(0, 160);
  return `This diagram could not be drawn. ${line}`.trim();
}

function show(block: HTMLElement, content: HTMLElement, failed: boolean): void {
  block.querySelectorAll(":scope > :not(pre)").forEach((old) => old.remove());
  block.append(content);
  block.querySelector("pre")!.hidden = !failed;
}

/** Draws every diagram that needs it: one at a time, nearest to the reader first. */
export async function draw(article: HTMLElement, remoteAllowed: boolean, cancelled: () => boolean): Promise<void> {
  const theme = currentTheme();
  const key = (block: Element) => `${theme}\n${sourceOf(block)}`;
  const queue = [...article.querySelectorAll<HTMLElement>(".md-mermaid:not(.md-mermaid-blocked)")].filter(
    (block) => drawn.get(block) !== key(block),
  );
  if (!queue.length) return;
  configure(theme);
  while (queue.length && !cancelled()) {
    // The reader may have scrolled since the last one.
    const distance = queue.map((block) => {
      const box = block.getBoundingClientRect();
      return Math.max(box.top - innerHeight, -box.bottom, 0);
    });
    const [block] = queue.splice(distance.indexOf(Math.min(...distance)), 1);
    const wanted = key(block!);
    try {
      const svg = await render(sourceOf(block!), remoteAllowed);
      if (key(block!) !== wanted) continue;
      show(block!, h("div", { class: "diagram" }, svg), false);
    } catch (error) {
      if (key(block!) !== wanted) continue;
      show(block!, h("p", { class: "diagram-error" }, reason(error)), true);
    }
    drawn.set(block!, wanted);
    await pause();
  }
}

/** Paper is white: in the dark theme every diagram gets a light twin that only shows in print. */
export async function drawForPrint(article: HTMLElement, remoteAllowed: boolean): Promise<void> {
  await draw(article, remoteAllowed, () => false);
  if (currentTheme() === "light") return;
  configure("light");
  for (const box of article.querySelectorAll<HTMLElement>(".diagram")) {
    if (box.nextElementSibling?.matches(".diagram-print")) continue;
    const svg = await render(sourceOf(box.parentElement!), remoteAllowed).catch(() => null);
    if (svg) box.after(h("div", { class: "diagram-print", "aria-hidden": "true" }, svg));
  }
}
