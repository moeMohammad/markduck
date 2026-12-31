import { control, expect, expectSamePlace, scrollTo, scrollTop, test, topOf } from "./app";
import { calls, change, doc, emit, openDocument } from "./backend";
import { long } from "./fixtures";

const three = [
  { path: "/work/one/README.md", ...long(40) },
  { path: "/work/two/README.md", html: "<h1 id='md-b'>Second</h1>" },
  { path: "/work/CHANGELOG.md", html: "<h1 id='md-c'>Third</h1>" },
];
const names = (page: import("@playwright/test").Page) => page.getByRole("tab").allTextContents();

test("one file has no tab strip; a second brings it", async ({ start }) => {
  const page = await start({ documents: [{ html: "<p>One</p>" }] });
  await expect(page.getByRole("tablist")).toBeHidden();
  await openDocument(page, doc({ tab: 2, name: "two.md", html: "<p>Two</p>" }));
  await expect(page.getByRole("tab")).toHaveCount(2);
  await expect(page.getByRole("tab", { name: "two.md" })).toHaveAttribute("aria-selected", "true");
  await expect(page.locator(".doc")).toHaveText("Two");
  expect((await calls(page, "activated")).map((call) => call.args.tab)).toEqual([1, 2]);
});

test("several files open at once in order, the first one active", async ({ start }) => {
  const page = await start();
  await page.evaluate((documents) => documents.forEach((document, i) => (window as any).mock.open(document, i === 0)),
    ["a", "b", "c"].map((name, i) => doc({ tab: i + 1, name: `${name}.md`, html: `<p>${name}</p>` })));
  await expect(page.getByRole("tab")).toHaveText(["a.md", "b.md", "c.md"]);
  await expect(page.locator(".doc")).toHaveText("a");
});

test("same names show their folder", async ({ start }) => {
  const page = await start({ documents: three });
  await expect(page.getByRole("tab")).toHaveText(["README.mdone", "README.mdtwo", "CHANGELOG.md"]);
});

test("switching keeps the scroll position and remembers it", async ({ start }) => {
  const page = await start({ documents: three });
  await scrollTo(page, 1500);
  await page.keyboard.press("Control+Tab");
  await expect(page.locator(".doc")).toHaveText("Second");
  const [saved] = await calls(page, "save_position");
  expect(saved!.args.tab).toBe(1);
  expect(saved!.args.position.line).toBeGreaterThan(20);
  await page.keyboard.press("Control+Shift+Tab");
  expect(await scrollTop(page)).toBeCloseTo(1500, -1);
  await page.keyboard.press("Control+3");
  await expect(page.locator(".doc")).toHaveText("Third");
  await emit(page, "tab_activated", { tab: 2 });
  await expect(page.locator(".doc")).toHaveText("Second");
});

test("a background tab is up to date when it comes to the front", async ({ start }) => {
  const page = await start({ documents: three });
  await change(page, 2, { html: "<h1 id='md-b'>Second, changed</h1>" });
  await page.keyboard.press("Control+2");
  await expect(page.locator(".doc")).toHaveText("Second, changed");
});

test("closing: middle click, button, shortcut, and the last one quits", async ({ start }) => {
  const page = await start({ documents: three });
  await page.getByRole("tab", { name: "CHANGELOG" }).click({ button: "middle" });
  await expect(page.getByRole("tab")).toHaveCount(2);
  await page.getByRole("button", { name: "Close README.md" }).first().click();
  await expect(page.locator(".doc")).toHaveText("Second");
  await expect(page.getByRole("tablist")).toBeHidden();
  expect(await calls(page, "quit")).toHaveLength(0);
  await page.keyboard.press("Control+w");
  await expect.poll(() => calls(page, "quit")).toHaveLength(1);
  expect((await calls(page, "close_tab")).map((call) => call.args.tab)).toEqual([3, 1, 2]);
});

test("dragging reorders", async ({ start }) => {
  const page = await start({ documents: three });
  const from = (await page.getByRole("tab").nth(0).boundingBox())!;
  const to = (await page.getByRole("tab").nth(2).boundingBox())!;
  await page.mouse.move(from.x + 30, from.y + 15);
  await page.mouse.down();
  await page.mouse.move(to.x + to.width - 10, to.y + 15, { steps: 12 });
  await page.mouse.up();
  expect(await names(page)).toEqual(["README.mdtwo", "CHANGELOG.md", "README.mdone"]);
  await page.keyboard.press("Control+1");
  await expect(page.locator(".doc")).toHaveText("Second");
});

test("arrow keys move between tabs", async ({ start }) => {
  const page = await start({ documents: three });
  await page.getByRole("tab").first().focus();
  await page.keyboard.press("ArrowRight");
  await expect(page.getByRole("tab").nth(1)).toBeFocused();
  await expect(page.locator(".doc")).toHaveText("Second");
  await page.keyboard.press("End");
  await page.keyboard.press("Delete");
  await expect(page.getByRole("tab")).toHaveCount(2);
});

test("many tabs scroll inside the strip", async ({ start }) => {
  const page = await start({
    documents: Array.from({ length: 20 }, (_, i) => ({ name: `chapter-${i + 1}.md`, html: `<p>${i + 1}</p>` })),
  });
  await page.keyboard.press("Control+9");
  await expect(page.getByRole("tab").last()).toBeInViewport({ ratio: 1 });
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
  await expect(control(page, "Menu")).toBeVisible();
});

test("where space is short the folder stays readable and the name gives way", async ({ start }) => {
  const page = await start({
    documents: ["alpha", "beta", "gamma/docs", "delta/docs", "a-really-long-project-name-that-cannot-fit"].map((folder) => (
      { path: `/work/${folder}/A longer name of a document.md`, html: `<p>${folder}</p>` })),
  });
  await page.setViewportSize({ width: 400, height: 500 });
  const tabs = await page.locator(".tab").evaluateAll((all) => all.map((tab) => {
    const [name, folder] = [...tab.children] as HTMLElement[];
    return { cut: folder!.scrollWidth > folder!.clientWidth, name: name!.clientWidth, inside: folder!.getBoundingClientRect().right <= tab.getBoundingClientRect().right };
  }));
  expect(tabs.map((tab) => tab.cut)).toEqual([false, false, false, false, true]);
  expect(tabs.every((tab) => tab.inside && tab.name > 15)).toBe(true);
});

test("the page of a background tab is made when it is first shown", async ({ start }) => {
  const page = await start({ documents: [{ name: "a.md", html: "<p>A</p>" }, { name: "b.md", ...long(40), position: { line: 99, offset: 10 } }] });
  await expect(page.getByRole("tab")).toHaveCount(2);
  await change(page, 2, { html: long(40, (n) => (n === 40 ? "Changed." : "")).html });
  await page.keyboard.press("Control+2");
  await expect(page.getByText("Changed.")).toBeAttached();
  expectSamePlace(await topOf(page, '[data-sourcepos^="99:"]'), -10);
});

test("the page can start again in the middle: all tabs return", async ({ start }) => {
  const page = await start({
    documents: [
      ...three.slice(0, 2),
      { name: "bad.md", problem: { kind: "unreadable", message: "“bad.md” could not be shown." } },
      { name: "far.md", ...long(40), position: { line: 99, offset: 10 } },
    ],
    active: 4,
  });
  await page.reload();
  await expect(page.getByRole("tab")).toHaveCount(4);
  await expect(page.getByRole("tab", { name: "far.md" })).toHaveAttribute("aria-selected", "true");
  expectSamePlace(await topOf(page, '[data-sourcepos^="99:"]'), -10);
  await page.keyboard.press("Control+3");
  await expect(page.locator(".screen")).toContainText("could not be shown");
  await expect(page.getByRole("button", { name: "Retry" })).toBeVisible();
  // Nothing asks for the document again by itself.
  expect(await calls(page, "reload")).toHaveLength(0);
  expect(await calls(page, "document")).toHaveLength(0);
});
