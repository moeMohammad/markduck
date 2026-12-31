import type { Page } from "@playwright/test";
import { expect, scrollTop, test } from "./app";
import { calls, change } from "./backend";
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

test("formulas made to hang the page stay source", async ({ start }) => {
  const math = (tex: string) => `<p><span class="md-math">${tex}</span></p>`;
  const page = await start({
    documents: [{
      hasMath: true,
      html: [
        `\\def\\a{${"x".repeat(1000)}}${"\\a".repeat(500)}`, "x".repeat(100_000),
        `\\def\\b{\\a\\a\\a}`.repeat(30), "y^2",
      ].map(math).join("") + math(`\\def\\a{${"x".repeat(290)}}${"\\a".repeat(95)}`).repeat(30),
    }],
  });
  await expect(page.locator(".md-math").nth(3).locator(".katex")).toHaveCount(1);
  await expect(page.locator(".md-math").nth(0)).toHaveText(/^\\def/);
  await expect(page.locator(".md-math").nth(1)).toHaveText(/^x{100000}$/);
  await page.keyboard.press("End");
  await expect.poll(() => scrollTop(page), { timeout: 3000 }).toBeGreaterThan(100);
});

test("table columns are never narrower than a word, unless the word is enormous", async ({ start }) => {
  const page = await start({
    documents: [{
      html: `<div class="md-table"><table><tr><th>Option</th><th>What it does</th><th>Address</th></tr>
        <tr><td><code>apiKey</code></td><td>${"Many words of explanation. ".repeat(12)}</td><td>https://example.com/${"a".repeat(120)}</td></tr>
        <tr><td><code>maximumRetries</code></td><td>${"More words. ".repeat(20)}</td><td>none</td></tr></table></div>`,
    }],
  });
  for (const width of [360, 960]) {
    await page.setViewportSize({ width, height: 700 });
    expect(await page.locator("td code").evaluateAll((all) => all.map((code) => code.getClientRects().length))).toEqual([1, 1]);
    const address = await page.locator("td").nth(2).evaluate((cell) => cell.getBoundingClientRect().width);
    expect(address).toBeLessThan(500);
  }
  // On paper there is no scrolling: everything has to fit between the margins.
  await page.evaluate(() => dispatchEvent(new Event("beforeprint")));
  await page.emulateMedia({ media: "print" });
  await page.setViewportSize({ width: 672, height: 900 });
  expect(await page.locator("table").evaluate((table) => table.getBoundingClientRect().right)).toBeLessThanOrEqual(673);
  await page.evaluate(() => dispatchEvent(new Event("afterprint")));
  expect(await page.locator("table").evaluate((table) => table.outerHTML.slice(0, 70))).toMatch(/^<table( style="")?>/);
});

test("blocked badges in a heading are small", async ({ start }) => {
  const badge = `<span class="md-remote-image" data-src="https://x.test/a.svg">build</span>`;
  const page = await start({ documents: [{ remoteImages: 2, html: `<h1>Title ${badge}</h1><p>${badge}</p>` }] });
  const [heading, text] = await page.locator(".md-remote-image").evaluateAll((all) => all.map((element) => element.getBoundingClientRect().height));
  expect(heading).toBe(text);
  expect(heading).toBeLessThan(30);
});

test("lists, tasks, quotes and tables start on the right in right-to-left text", async ({ start }) => {
  const html = (word: string) => `<h1>دليل</h1>
    <ul id="md-list"><li>${word} عنصر<ul id="md-nested"><li>متداخل</li></ul></li><li id="md-english">English.</li></ul>
    <ul><li class="md-task" id="md-task"><input type="checkbox" checked="" disabled=""> مهمة</li></ul>
    <blockquote id="md-quote"><p>اقتباس</p></blockquote>
    <div class="md-alert md-alert-note" id="md-alert"><p class="md-alert-title">Note</p><p>ملاحظة <code>--flag</code></p></div>
    <div class="md-table" id="md-table"><table><tr><td>واحد</td><td>12</td></tr></table></div>
    <ol id="md-ltr"><li>One</li><li>عنصر</li></ol>
    <div dir="ltr"><ul id="md-author"><li>عنصر</li></ul></div>`;
  const page = await start({ documents: [{ html: html("أول") }] });
  const check = async () => {
    const found = await page.evaluate(() => {
      const box = (selector: string) => document.querySelector(selector)!.getBoundingClientRect();
      const words = (selector: string) => {
        const range = document.createRange();
        range.selectNodeContents(document.querySelector(selector)!);
        return range.getBoundingClientRect();
      };
      const style = (selector: string) => getComputedStyle(document.querySelector(selector)!);
      const cells = [...document.querySelectorAll("#md-table td")].map((cell) => cell.getBoundingClientRect().left);
      return {
        list: style("#md-list").direction, nested: style("#md-nested").direction, english: style("#md-ltr").direction,
        author: style("#md-author").direction,
        englishAtBullet: Math.abs(words("#md-english").right - box("#md-list > li").right) < 2,
        checkboxBesideText: box("#md-task input").left >= box("#md-task").right,
        checkboxInside: box("#md-task input").right <= box(".doc").right + 1,
        quote: style("#md-quote").borderRightWidth, alert: style("#md-alert").borderRightWidth,
        columns: cells[0]! > cells[1]!, tableAtRight: Math.abs(box("#md-table table").right - box(".doc").right) < 1,
      };
    });
    expect(found).toEqual({
      list: "rtl", nested: "rtl", english: "ltr", author: "ltr", englishAtBullet: true, checkboxBesideText: true, checkboxInside: true,
      quote: "2px", alert: "2px", columns: true, tableAtRight: true,
    });
  };
  await check();
  await page.locator("#md-list").evaluate((list) => ((list as any).marked = true));
  await change(page, 1, { html: html("ثالث") });
  await expect(page.locator("#md-list")).toContainText("ثالث");
  await check();
  expect(await page.locator("#md-list").evaluate((list) => (list as any).marked)).toBe(true);
  await page.emulateMedia({ media: "print" });
  await check();
});
