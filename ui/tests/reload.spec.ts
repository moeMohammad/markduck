import type { Page } from "@playwright/test";
import { expect, scrollTo, scrollTop, test, topOf, expectSamePlace } from "./app";
import { calls, change, emit } from "./backend";
import { long, readme } from "./fixtures";

/** Marks live elements, to see later whether they are still the same ones. */
const mark = (page: Page, selector: string) =>
  page.evaluate((selector) => document.querySelectorAll(selector).forEach((element) => ((element as any).marked = true)), selector);
const marked = (page: Page, selector: string) =>
  page.evaluate((selector) => [...document.querySelectorAll(selector)].map((element) => !!(element as any).marked), selector);

test("text above, below and at the reading position can change without moving it", async ({ start }) => {
  const page = await start({ documents: [long(40)] });
  await scrollTo(page, 3000);
  const target = "#md-section-13";
  const before = await topOf(page, target);
  await mark(page, ".doc > *");

  await change(page, 1, long(40, (n) => (n === 2 ? "A new paragraph near the top." : "")));
  await expect(page.getByText("A new paragraph near the top.")).toBeAttached();
  expectSamePlace(await topOf(page, target), before);

  await change(page, 1, long(40, (n) => (n === 30 ? "Far below." : "")));
  await expect(page.getByText("Far below.")).toBeAttached();
  expectSamePlace(await topOf(page, target), before);

  // Every old block is the same element, with new line numbers.
  // Many saves in a row do not add up to a drift.
  for (let i = 0; i < 20; i++) await change(page, 1, long(40, (n) => (n === 3 ? "x ".repeat(i * 9 + 1) : "")));
  await expect(page.getByText(/^(x ){172}/)).toBeAttached();
  expectSamePlace(await topOf(page, target), before);
  await change(page, 1, long(40, (n) => (n === 30 ? "Far below." : "")));
  await expect(page.getByText("Far below.")).toBeAttached();

  expect((await marked(page, ".doc > *")).filter((same) => !same)).toHaveLength(1);
  await expect(page.locator("#md-section-40")).toHaveAttribute("data-sourcepos", /^317:/);
});

test("removing the block at the top edge keeps its neighbours still", async ({ start }) => {
  const document = long(40);
  const page = await start({ documents: [document] });
  await page.locator("#md-section-10").evaluate((element) => element.scrollIntoView());
  await expect.poll(() => scrollTop(page)).toBeGreaterThan(1000);
  await page.locator("#reader").evaluate((element) => (element.scrollTop += 5));
  await page.waitForTimeout(50);
  const next = await topOf(page, "#md-section-11");
  await change(page, 1, { html: document.html.replace(/<h2[^>]*id="md-section-10">.*?<\/h2>\n/, "") });
  await expect(page.locator("#md-section-10")).toHaveCount(0);
  expectSamePlace(await topOf(page, "#md-section-11"), next);
});

test("at the very top, new text at the top is shown", async ({ start }) => {
  const page = await start({ documents: [long(40)] });
  await change(page, 1, long(40, (n) => (n === 1 ? "New first paragraph." : "")));
  await expect(page.getByText("New first paragraph.")).toBeInViewport();
  expect(await scrollTop(page)).toBe(0);
});

test("unchanged diagrams, math, open sections and buttons stay as they are", async ({ start }) => {
  const page = await start({ documents: [readme] });
  await expect(page.locator(".diagram svg")).toBeVisible();
  await expect(page.locator(".md-math .katex")).toHaveCount(5);
  await page.getByText("Why 37 constituents?").click();
  await mark(page, ".diagram svg, .katex, .copy, details, .doc > p");

  const shifted = readme.html
    .replace(/data-sourcepos="(\d+):(\d+)-(\d+):/g, (_, a, b, c) => `data-sourcepos="${+a + 2}:${b}-${+c + 2}:`)
    .replace("<h1", "<p data-sourcepos='1:1-1:9'>A new line at the top.</p><h1")
    .replace("somewhat worse up rivers", "much worse up rivers");
  await change(page, 1, { html: shifted });
  await expect(page.getByText("much worse up rivers")).toBeVisible();

  expect(await marked(page, ".diagram svg")).toEqual([true]);
  expect(await marked(page, ".katex")).toEqual([true, true, true, true, true]);
  expect(await marked(page, ".copy")).toEqual([true, true]);
  expect(await marked(page, "details")).toEqual([true, true]);
  await expect(page.locator("details").last()).toHaveAttribute("open", "");
  await expect(page.locator(".md-mermaid")).toHaveAttribute("data-sourcepos", "47:1-52:3");
  // The edited paragraph itself was edited in place.
  expect(await page.getByText("much worse up rivers").evaluate((element) => !!(element as any).marked)).toBe(true);
});

test("changed math and diagrams are drawn again, and only those", async ({ start }) => {
  const diagram = (label: string) => `<div class="md-mermaid"><pre><code>flowchart LR\n  A --> ${label}</code></pre></div>`;
  const html = (label: string, tex: string) =>
    `<p>Has <span class="md-math">${tex}</span> and <span class="md-math">y</span></p>${diagram("Same")}<ul><li>${diagram(label)}</li></ul>`;
  const page = await start({ documents: [{ html: html("Old", "a"), hasMath: true, hasMermaid: true }] });
  await expect(page.locator(".diagram svg")).toHaveCount(2);
  await mark(page, ".diagram svg, .katex");
  await change(page, 1, { html: html("New", "b") });
  await expect(page.locator(".diagram svg").last()).toContainText("New");
  await expect(page.locator(".katex-mathml annotation").first()).toHaveText("b");
  expect(await marked(page, ".diagram svg")).toEqual([true, false]);
  expect(await marked(page, ".katex")).toEqual([false, true]);
});

test("a code block that changes keeps its copy button", async ({ start }) => {
  const block = (text: string) => `<div class="md-code"><pre><code>${text}\n</code></pre></div>`;
  const page = await start({ documents: [{ html: block("one") }] });
  await expect(page.locator(".copy")).toHaveCount(1);
  await change(page, 1, { html: block("<span class='hl-keyword'>two</span> three") });
  await expect(page.locator("pre")).toHaveText("two three\n");
  await expect(page.locator(".copy")).toHaveCount(1);
  await page.locator(".md-code").hover();
  await page.locator(".copy").click();
  await expect(page.locator(".copy")).toHaveText("Copied");
  expect(await page.evaluate(() => (window as any).mock.calls.findLast((call: any) => call.command === "copy_text").args.text)).toBe("two three");
});

test("an answer that is older than what is shown is ignored", async ({ start }) => {
  const page = await start({ documents: [{ html: "<p>Now</p>", revision: 7 }] });
  await page.evaluate(() => {
    const { invoke } = (window as any).__TAURI_INTERNALS__;
    (window as any).__TAURI_INTERNALS__.invoke = async (command: string, args: any) => {
      const result = await invoke(command, args);
      return command === "document" ? { ...result, html: "<p>Before</p>", revision: 3 } : result;
    };
  });
  await emit(page, "document_updated", { tab: 1 });
  await page.waitForTimeout(100);
  await expect(page.locator(".doc")).toHaveText("Now");
});

test("a deleted file keeps its content and says so", async ({ start }) => {
  const page = await start({ documents: [{ html: "<p>Still here</p>" }] });
  await emit(page, "document_missing", { tab: 1 });
  await expect(page.locator("#gone")).toBeVisible();
  await expect(page.locator(".doc")).toHaveText("Still here");
  await change(page, 1, { html: "<p>Back again</p>", gone: false });
  await expect(page.locator("#gone")).toBeHidden();
  await expect(page.locator(".doc")).toHaveText("Back again");
});

test("the reading position is restored", async ({ start }) => {
  const document = long(40);
  const page = await start({ documents: [{ ...document, position: { line: 99, offset: 10 } }] });
  const top = await topOf(page, '[data-sourcepos^="99:"]');
  expectSamePlace(top, -10);
});

test("a fragment beats the remembered position", async ({ start }) => {
  const page = await start({
    documents: [{ ...long(40), position: { line: 99, offset: 10 }, fragment: "md-section-30" }],
  });
  expectSamePlace(await topOf(page, "#md-section-30"), 28);
});

test("the text stays put when the window or the text size changes", async ({ start }) => {
  const page = await start({ documents: [long(40)] });
  await scrollTo(page, 4000);
  const first = await page.evaluate(() => {
    const top = document.querySelector("#reader")!.getBoundingClientRect().top;
    const element = [...document.querySelectorAll(".doc > *")].find((block) => block.getBoundingClientRect().bottom > top)!;
    return element.getAttribute("data-sourcepos");
  });
  const inView = () => topOf(page, `[data-sourcepos="${first}"]`);
  await page.setViewportSize({ width: 500, height: 800 });
  await expect.poll(async () => Math.abs(await inView())).toBeLessThan(150);
  await page.keyboard.press("Control+=");
  await expect.poll(async () => Math.abs(await inView())).toBeLessThan(150);
});

test("a file that is empty or cut off for a moment does not lose the place", async ({ start }) => {
  const page = await start({ documents: [long(40)] });
  await scrollTo(page, 3000);
  const before = await topOf(page, "#md-section-13");
  await change(page, 1, { html: "" });
  await expect(page.locator(".doc > *")).toHaveCount(0);
  await change(page, 1, { html: long(5).html });
  await expect(page.locator("#md-section-5")).toBeAttached();
  await page.waitForTimeout(200);
  // The place Rust knows is still the one the reader chose.
  const saved = (await calls(page, "save_position")).at(-1)!.args.position;
  expect(saved.line).toBeGreaterThan(60);
  await change(page, 1, { html: long(40, (n) => (n === 2 ? "New above." : "")).html });
  await expect(page.locator("#md-section-13")).toBeAttached();
  expectSamePlace(await topOf(page, "#md-section-13"), before);
});

test("scrolling in the short version gives the old place up", async ({ start }) => {
  const page = await start({ documents: [long(40)] });
  await scrollTo(page, 5000);
  await change(page, 1, { html: long(12).html });
  await expect(page.locator("#md-section-13")).toHaveCount(0);
  await scrollTo(page, 700);
  const before = await topOf(page, "#md-section-4");
  await change(page, 1, { html: long(40).html });
  await expect(page.locator("#md-section-13")).toBeAttached();
  expectSamePlace(await topOf(page, "#md-section-4"), before);
});

test("the position reaches Rust while the reader is still scrolling", async ({ start }) => {
  const page = await start({ documents: [long(40)] });
  await page.waitForTimeout(150);
  const count = async () => (await calls(page, "save_position")).length;
  const before = await count();
  await page.locator("#reader").evaluate(async (reader) => {
    for (let i = 1; i <= 25; i++) {
      reader.scrollTop = i * 100;
      await new Promise((resolve) => setTimeout(resolve, 20));
    }
  });
  const during = (await count()) - before;
  expect(during).toBeGreaterThanOrEqual(3);
  expect(during).toBeLessThanOrEqual(12);
  await page.waitForTimeout(150);
  const line = await page.evaluate(() => {
    const top = document.querySelector("#reader")!.getBoundingClientRect().top;
    const block = [...document.querySelectorAll(".doc > *")].find((element) => element.getBoundingClientRect().bottom > top)!;
    return parseInt(block.getAttribute("data-sourcepos")!);
  });
  expect((await calls(page, "save_position")).at(-1)!.args.position.line).toBe(line);
});

test("notices come and go with an update, and leave the text and the image line alone", async ({ start }) => {
  const page = await start({ documents: [{ ...long(40), remoteImages: 1 }] });
  await scrollTo(page, 3000);
  const before = await topOf(page, "#md-section-13");
  await change(page, 1, { notices: ["Changes to this file do not show by themselves."] });
  await expect(page.locator(".notice")).toHaveText(["Changes to this file do not show by themselves.", /1 remote image blocked/]);
  expectSamePlace(await topOf(page, "#md-section-13"), before);
  await expect(page.getByRole("status").filter({ hasText: "do not show by themselves" })).toBeAttached();
  await change(page, 1, { notices: [] });
  await expect(page.locator(".notice")).toHaveText([/1 remote image blocked/]);
  expectSamePlace(await topOf(page, "#md-section-13"), before);
});

test("a missing picture shows its description, and the picture once it is there", async ({ start, page }) => {
  let there = false;
  const picture = Buffer.from("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==", "base64");
  await page.route("**/pictures/**", (route) =>
    route.fulfill(there ? { contentType: "image/png", body: picture } : { contentType: "text/plain", body: "no" }));
  const html = (text: string) =>
    `<p>${text} <img src="/pictures/logo.png" alt="Company logo" width="200" height="200"> <a href="x"><img src="/pictures/my%20chart.png?v=1" alt=""></a></p><p>After</p>`;
  await start({ documents: [{ html: html("One") }] });
  const boxes = page.locator(".md-missing-image");
  await expect(boxes).toHaveText(["Company logo", "my chart.png"]);
  await expect(page.locator(".doc img")).toHaveCount(0);
  await boxes.last().evaluate((element) => ((element as any).marked = true));

  await change(page, 1, { html: html("Two") });
  await expect(page.locator(".doc p").first()).toContainText("Two Company logo my chart.png");
  expect(await boxes.last().evaluate((element) => (element as any).marked)).toBe(true);

  there = true;
  await change(page, 1, { html: html("Two") });
  await expect(page.locator(".doc img")).toHaveCount(2);
  await expect(boxes).toHaveCount(0);
  await expect.poll(() => page.locator(".doc img").first().evaluate((image: HTMLImageElement) => image.naturalWidth)).toBe(1);
});

test("near the end, a wider window does not move the reader to the end", async ({ start }) => {
  const page = await start({ documents: [{ ...long(40), position: { line: 251, offset: 4 } }] });
  const place = () => topOf(page, '[data-sourcepos^="251:"]');
  expectSamePlace(await place(), -4);
  await page.setViewportSize({ width: 260, height: 600 });
  await expect.poll(place).toBeCloseTo(-4, -1);
  // The text is now far shorter than the old scroll position.
  await page.setViewportSize({ width: 1200, height: 600 });
  await expect.poll(place).toBeCloseTo(-4, -1);
  await page.waitForTimeout(150);
  expect((await calls(page, "save_position")).at(-1)!.args.position.line).toBe(251);
});
