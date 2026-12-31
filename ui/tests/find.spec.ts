import type { Page } from "@playwright/test";
import { control, expect, scrollTop, test } from "./app";
import { change } from "./backend";
import { long } from "./fixtures";

const count = (page: Page) => page.locator(".find-count");
const highlighted = (page: Page, name = "find") =>
  page.evaluate((name) => [...(CSS.highlights.get(name) ?? [])].map(String), name);

test("counts, steps and wraps around", async ({ start }) => {
  const page = await start({ documents: [long(20)] });
  await page.keyboard.press("Control+f");
  await page.keyboard.type("SECTION 1");
  // Heading and three paragraphs each, for 1 and 10 to 19.
  await expect(count(page)).toHaveText("1 of 44");
  await page.keyboard.press("Enter");
  await expect(count(page)).toHaveText("2 of 44");
  await page.keyboard.press("Shift+Enter");
  await page.keyboard.press("Shift+Enter");
  await expect(count(page)).toHaveText("44 of 44");
  expect(await scrollTop(page)).toBeGreaterThan(1000);
  expect(await highlighted(page, "find-current")).toEqual(["section 1"]);
  await page.keyboard.press("Escape");
  await expect(page.getByRole("search")).toBeHidden();
  expect(await highlighted(page)).toEqual([]);
});

test("n and N work once the text has focus, and reopen the bar", async ({ start }) => {
  const page = await start({ documents: [long(5)] });
  await page.keyboard.press("/");
  await page.keyboard.type("second paragraph");
  await expect(count(page)).toHaveText("1 of 5");
  await page.keyboard.press("Escape");
  await page.keyboard.press("n");
  await expect(count(page)).toHaveText("1 of 5");
  await page.keyboard.press("n");
  await expect(count(page)).toHaveText("2 of 5");
  await page.keyboard.press("Shift+N");
  await expect(count(page)).toHaveText("1 of 5");
});

test("matches cross inline elements and line ends, but not blocks", async ({ start }) => {
  const page = await start({ documents: [{ html: "<p>One <em>two</em> thr<b>ee</b>\nfour</p><p>five</p>" }] });
  await page.keyboard.press("Control+f");
  await page.keyboard.type("two three four");
  await expect(count(page)).toHaveText("1 of 1");
  await page.locator("#find-input").fill("four five");
  await expect(count(page)).toHaveText("No results");
  await page.locator("#find-input").fill("fourfive");
  await expect(count(page)).toHaveText("No results");
});

test("opens a collapsed section when a match in it is reached", async ({ start }) => {
  const page = await start({
    documents: [{ html: "<p>treasure</p><details><summary>More</summary><details><summary>Deeper</summary><p>treasure</p></details></details>" }],
  });
  await page.keyboard.press("Control+f");
  await page.keyboard.type("treasure");
  await expect(count(page)).toHaveText("1 of 2");
  await expect(page.locator("details p")).toBeHidden();
  await page.keyboard.press("Enter");
  await expect(page.locator("details p")).toBeVisible();
});

test("keeps working through a live reload", async ({ start }) => {
  const page = await start({ documents: [{ html: "<p>one duck</p><p>two ducks</p>" }] });
  await page.keyboard.press("Control+f");
  await page.keyboard.type("duck");
  await page.keyboard.press("Enter");
  await expect(count(page)).toHaveText("2 of 2");
  await change(page, 1, { html: "<p>one duck</p><p>a new duck</p><p>two ducks</p>" });
  await expect(count(page)).toHaveText("3 of 3");
  expect((await highlighted(page)).length + (await highlighted(page, "find-current")).length).toBe(3);
  await expect(page.locator("#find-input")).toBeFocused();
});

test("is quick in a large document", async ({ start }) => {
  const page = await start({ documents: [long(4000)] });
  await page.keyboard.press("Control+f");
  const time = await page.evaluate(() => {
    const input = document.querySelector<HTMLInputElement>("#find-input")!;
    const started = performance.now();
    input.value = "e";
    input.dispatchEvent(new Event("input"));
    return performance.now() - started;
  });
  await expect(count(page)).toHaveText(/^1 of \d{5,}$/);
  expect(time).toBeLessThan(1500);
});

test("without the highlight API, marks are drawn over the text", async ({ start }) => {
  const page = await start({ documents: [{ html: "<p id='md-p'>one duck, two ducks</p>" }], withoutHighlights: true });
  await page.keyboard.press("Control+f");
  await page.keyboard.type("duck");
  await expect(page.locator(".find-overlay > div")).toHaveCount(2);
  const mark = (await page.locator(".find-overlay > .is-current").boundingBox())!;
  const text = (await page.locator("#md-p").boundingBox())!;
  expect(mark.y).toBeGreaterThanOrEqual(text.y - 2);
  expect(mark.y + mark.height).toBeLessThanOrEqual(text.y + text.height + 2);
  expect(await page.locator("#md-p").innerHTML()).toBe("one duck, two ducks");
});

test("fits a narrow window", async ({ start }) => {
  const page = await start({ documents: [long(3)] });
  await page.setViewportSize({ width: 360, height: 500 });
  await page.keyboard.press("Control+f");
  await page.keyboard.type("paragraph");
  await expect(page.getByRole("button", { name: "Close find" })).toBeInViewport({ ratio: 1 });
  await page.getByRole("button", { name: "Close find" }).click();
  await expect(control(page, "Menu")).toBeVisible();
});

test("each tab keeps its own match", async ({ start }) => {
  const page = await start({ documents: [{ name: "a.md", ...long(20) }, { name: "b.md", html: "<p>section 1</p><p>section 1</p>" }] });
  await page.keyboard.press("Control+f");
  await page.keyboard.type("section 1");
  for (let i = 0; i < 9; i++) await page.keyboard.press("Enter");
  await expect(count(page)).toHaveText("10 of 44");
  const top = await scrollTop(page);
  await page.keyboard.press("Control+2");
  await expect(count(page)).toHaveText("1 of 2");
  await page.keyboard.press("n");
  await expect(count(page)).toHaveText("2 of 2");
  await page.keyboard.press("Control+1");
  await expect(count(page)).toHaveText("10 of 44");
  expect(await scrollTop(page)).toBe(top);
  await page.keyboard.press("Control+2");
  await expect(count(page)).toHaveText("2 of 2");
});
