import { expect, scrollTo, scrollTop, test, topOf } from "./app";
import { calls, type Scenario } from "./backend";
import { long } from "./fixtures";

const body = long(30);
const scenario: Scenario = {
  documents: [{
    path: "/docs/start.md", ...body,
    html: body.html + `<p><a href="other.md">Other</a> <a href="#section-3">Up</a> <a href="https://example.com/a?b=1">Web</a>
      <a href="ftp://x">Odd</a> <a href="gone.md">Gone</a> <a href="#nowhere">Nowhere</a></p>`,
  }],
  files: { "/docs/other.md": { html: "<h1 id='md-other'>Other</h1><p><a href='start.md'>Back to start</a></p>" } },
  links: {
    "other.md": { kind: "document", path: "/docs/other.md" },
    "start.md": { kind: "document", path: "/docs/start.md" },
    "gone.md": { kind: "failed", message: "gone.md could not be found." },
  },
};

test("another document opens in the same tab, with back and forward", async ({ start }) => {
  const page = await start(scenario);
  await scrollTo(page, 100_000);
  const before = await scrollTop(page);
  await page.getByRole("link", { name: "Other" }).click();
  await expect(page.locator(".doc h1")).toHaveText("Other");
  expect(await scrollTop(page)).toBe(0);
  await page.keyboard.press("Alt+ArrowLeft");
  await expect(page.locator(".doc h1")).toHaveText("Long document");
  await expect.poll(() => scrollTop(page)).toBeCloseTo(before, -1);
  await page.keyboard.press("Alt+ArrowRight");
  await expect(page.locator(".doc h1")).toHaveText("Other");
  await expect(page.getByRole("tab")).toHaveCount(0);
  // The position of the first file was saved while the tab still showed it.
  const order = (await calls(page)).map((call) => call.command);
  expect(order.indexOf("save_position")).toBeLessThan(order.indexOf("follow_link"));
});

test("a heading link scrolls and adds a back step", async ({ start }) => {
  const page = await start(scenario);
  await scrollTo(page, 100_000);
  const before = await scrollTop(page);
  await page.getByRole("link", { name: "Up" }).click();
  await expect.poll(() => topOf(page, "#md-section-3")).toBeCloseTo(28, 0);
  await page.keyboard.press("Alt+ArrowLeft");
  await expect.poll(() => scrollTop(page)).toBeCloseTo(before, -1);
  await page.keyboard.press("Alt+ArrowRight");
  await expect.poll(() => topOf(page, "#md-section-3")).toBeCloseTo(28, 0);
});

test("new tab with Ctrl or the middle button; the address goes to Rust as written", async ({ start }) => {
  const page = await start(scenario);
  await page.getByRole("link", { name: "Other" }).click({ modifiers: ["Control"] });
  await page.getByRole("link", { name: "Other" }).click({ button: "middle" });
  await page.getByRole("link", { name: "Web" }).click();
  await page.getByRole("link", { name: "Odd" }).focus();
  await page.keyboard.press("Enter");
  await expect.poll(async () => (await calls(page, "follow_link")).map(({ args }) => [args.href, args.newTab])).toEqual([
    ["other.md", true], ["other.md", true], ["https://example.com/a?b=1", false], ["ftp://x", false],
  ]);
  expect(page.url()).toBe("http://localhost:4173/");
});

test("failures say so in one sentence", async ({ start }) => {
  const page = await start(scenario);
  await page.getByRole("link", { name: "Gone" }).click();
  await expect(page.locator("#toast")).toHaveText("gone.md could not be found.");
  await expect(page.getByRole("status").filter({ hasText: "gone.md could not be found." })).toBeAttached();
  await page.getByRole("link", { name: "Nowhere" }).click();
  await expect(page.locator("#toast")).toHaveText("That section is not in this document.");
});

test("the destination shows on hover and on focus", async ({ start }) => {
  const page = await start({
    documents: [{ html: `<p><a href="https://аpple.com/x">apple.com</a> <a href="a\u202Edm.md">b</a> text</p>` }],
  });
  await page.getByRole("link", { name: "apple.com" }).hover();
  await expect(page.locator("#link-target")).toHaveText("https://xn--pple-43d.com/x");
  await page.mouse.move(5, 500);
  await expect(page.locator("#link-target")).toBeHidden();
  await page.getByRole("link", { name: "b", exact: true }).focus();
  await expect(page.locator("#link-target")).toHaveText("a%E2%80%AEdm.md");
});

test("the end of a long host stays visible", async ({ start }) => {
  const host = `accounts.google.com.${"a".repeat(60)}.b.evil.test`;
  const page = await start({ documents: [{ html: `<p><a href="https://${host}/login/${"x/".repeat(200)}">a</a> <a href="https://example.com/${"x/".repeat(200)}">b</a></p>` }] });
  const visible = (selector: string) => page.locator(selector).evaluate((element) => {
    const box = element.getBoundingClientRect();
    const frame = document.querySelector("#link-target")!.getBoundingClientRect();
    return element.scrollWidth <= element.clientWidth && box.left >= frame.left && box.right <= frame.right;
  });
  for (const width of [360, 960]) {
    await page.setViewportSize({ width, height: 600 });
    await page.getByRole("link", { name: "a" }).hover();
    await expect(page.locator(".link-end")).toHaveText(/a\.b\.evil\.test$/);
    expect(await visible(".link-end")).toBe(true);
    await page.getByRole("link", { name: "b" }).hover();
    await expect(page.locator(".link-end")).toHaveText("example.com");
    // Nothing of a short host is cut.
    expect(await visible(".link-start")).toBe(true);
    expect(await visible(".link-end")).toBe(true);
  }
});
