import type { Page } from "@playwright/test";
import { expect, test } from "./app";
import { calls } from "./backend";
import { readme } from "./fixtures";

const diagram = (source: string) => `<div class="md-mermaid"><pre><code>${source}</code></pre></div>`;
const background = (page: Page) => page.evaluate(() => getComputedStyle(document.body).backgroundColor);

test("math and diagrams load only when a document has them", async ({ start, page }) => {
  const loaded: string[] = [];
  page.on("request", (request) => loaded.push(request.url()));
  await start({ documents: [{ html: "<p>Just text</p>" }] });
  await page.waitForTimeout(200);
  expect(loaded.filter((url) => url.endsWith(".js"))).toHaveLength(1);
});

test("broken math shows its source, broken diagrams also say why", async ({ start }) => {
  const page = await start({
    documents: [{
      hasMath: true, hasMermaid: true,
      html: `<p><span class="md-math">\\frac{1</span> <span class="md-math">\\href{javascript:alert(1)}{x}</span></p>${diagram("flowchart LR\n A --> ")}${diagram("flowchart LR\n A --> B")}`,
    }],
  });
  await expect(page.locator(".md-math").first()).toContainText("\\frac{1");
  await expect(page.locator(".doc a")).toHaveCount(0);
  await expect(page.locator(".diagram-error")).toContainText("This diagram could not be drawn.");
  await expect(page.locator(".md-mermaid pre").first()).toBeVisible();
  await expect(page.locator(".md-mermaid pre").last()).toBeHidden();
  await expect(page.locator(".diagram svg")).toHaveCount(1);
});

test("a diagram cannot loosen its own rules or fetch anything", async ({ start }) => {
  const page = await start({
    documents: [{
      hasMermaid: true,
      html: [
        `%%{init: {"securityLevel": "loose", "themeCSS": "* { background: url(https://evil.example/x) }"}}%%\nflowchart LR\n A --> B\n click A call alert(1)`,
        `flowchart LR\n A["&lt;img src='https://evil.example/y.png' onerror='alert(1)'&gt;"] --> B`,
        `flowchart LR\n A --> B\n style A fill:url(https://evil.example/z)`,
      ].map(diagram).join(""),
    }],
  });
  await expect(page.locator(".md-mermaid > :is(.diagram, .diagram-error)")).toHaveCount(3);
  // The fixture fails on any request that leaves the app; this looks at the markup as well.
  const markup = await page.locator(".diagram").evaluateAll((all) => all.map((element) => element.innerHTML).join());
  expect(markup).not.toMatch(/url\(["']?https?:|<image|<script|\son\w+=/i);
});

test("a blocked diagram stays source code until images are allowed", async ({ start }) => {
  const page = await start({
    documents: [{
      hasMermaid: true, remoteImages: 1,
      html: `<div class="md-mermaid md-mermaid-blocked"><pre><code>flowchart LR\n A --> B</code></pre></div>`,
    }],
  });
  await page.waitForTimeout(300);
  await expect(page.locator(".md-mermaid pre")).toBeVisible();
  await expect(page.locator(".diagram")).toHaveCount(0);
  await page.getByRole("button", { name: "Load images" }).click();
  await expect(page.locator(".diagram svg")).toBeVisible();
});

test("the theme changes live and diagrams follow", async ({ start }) => {
  const page = await start({ documents: [readme] });
  await expect(page.locator(".diagram svg")).toBeVisible();
  const light = await page.locator(".diagram").innerHTML();
  expect(await background(page)).toBe("rgb(253, 253, 252)");
  await page.emulateMedia({ colorScheme: "dark" });
  expect(await background(page)).toBe("rgb(22, 22, 21)");
  await expect.poll(() => page.locator(".diagram").innerHTML()).not.toBe(light);
  await expect(page.locator(".diagram svg")).toHaveCount(1);
});

test("print is light, bare and complete, even in the dark theme", async ({ start }) => {
  const page = await start({ documents: [readme, { name: "b.md" }] });
  await page.emulateMedia({ colorScheme: "dark" });
  await expect(page.locator(".diagram svg")).toBeVisible();
  await page.keyboard.press("Control+p");
  await expect.poll(() => calls(page, "print")).toHaveLength(1);
  await expect(page.locator("details:not([open])")).toHaveCount(0);

  await page.emulateMedia({ media: "print", colorScheme: "dark" });
  const colours = await page.evaluate(() => ({
    text: getComputedStyle(document.querySelector(".doc p")!).color,
    code: getComputedStyle(document.querySelector(".hl-keyword")!).color,
    page: getComputedStyle(document.body).backgroundColor,
  }));
  expect(colours).toEqual({ text: "rgb(31, 31, 30)", code: "rgb(138, 75, 8)", page: "rgba(0, 0, 0, 0)" });
  for (const part of ["#strip", "#controls", ".copy", ".diagram"]) await expect(page.locator(part).first()).toBeHidden();
  await expect(page.locator(".diagram-print svg")).toBeVisible();
  // Nothing is cut off by a scrolling box.
  expect(await page.evaluate(() => document.documentElement.scrollHeight > innerHeight)).toBe(true);

  await page.emulateMedia({ media: "screen", colorScheme: "dark" });
  await page.evaluate(() => dispatchEvent(new Event("afterprint")));
  await expect(page.locator("details[open]")).toHaveCount(0);
});

test("the page never scrolls sideways; wide tables and code do, also by keyboard", async ({ start }) => {
  const wide = "word_".repeat(80);
  const page = await start({
    documents: [{
      html: `<div class="md-code"><pre><code>${wide}</code></pre></div><p>${wide}</p>
        <div class="md-table"><table><tr>${`<td>${wide.slice(0, 60)}</td>`.repeat(6)}</tr></table></div>`,
    }],
  });
  for (const width of [360, 960]) {
    await page.setViewportSize({ width, height: 700 });
    expect(await page.locator("#reader").evaluate((element) => element.scrollWidth <= element.clientWidth)).toBe(true);
  }
  await expect(page.locator("pre")).toHaveAttribute("tabindex", "0");
  await expect(page.locator(".md-table")).toHaveAttribute("tabindex", "0");
});

test("everything interactive has a name, and focus can be seen", async ({ start }) => {
  const page = await start({ documents: [readme, { name: "b.md" }] });
  const nameless = await page.locator("button, a[href], input:not([disabled])").evaluateAll((all) =>
    all.filter((element) => !(element.getAttribute("aria-label") || element.textContent!.trim())).map((element) => element.outerHTML));
  expect(nameless).toEqual([]);
  await expect(page.getByRole("main")).toBeVisible();
  await page.keyboard.press("Tab");
  const outline = await page.evaluate(() => getComputedStyle(document.activeElement!).outlineStyle);
  expect(outline).toBe("solid");
});
