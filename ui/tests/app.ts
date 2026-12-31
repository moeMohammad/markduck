import { test as base, expect, type Page } from "@playwright/test";
import { install, type Scenario } from "./backend";

/**
 * Every test also checks that nothing broke the security policy, threw an error, or asked for
 * anything outside the app.
 */
export const test = base.extend<{ start: (scenario?: Scenario) => Promise<Page> }>({
  start: async ({ page, baseURL }, use) => {
    const problems: string[] = [];
    page.on("pageerror", (error) => problems.push(`error: ${error.message}`));
    page.on("console", (message) => {
      // Only Chrome asks for this, and only for pages from a web server.
      if (message.location().url.endsWith("/favicon.ico")) return;
      if (message.type() === "error") problems.push(`console: ${message.text()}`);
    });
    page.on("request", (request) => {
      const url = request.url();
      if (!url.startsWith(baseURL!) && !url.startsWith("data:") && !url.startsWith("blob:")) problems.push(`request: ${url}`);
    });
    await use(async (scenario = {}) => {
      await install(page, scenario);
      await page.goto("/");
      await expect.poll(() => page.evaluate(() => (window as any).mock.calls.some((call: any) => call.command === "painted"))).toBe(true);
      // The first frame leaves out what is below the window.
      await expect(page.locator("#reader:is(.is-cut, .is-still)")).toHaveCount(0);
      return page;
    });
    expect(problems).toEqual([]);
  },
});

export { expect };

export const scrollTop = (page: Page) => page.locator("#reader").evaluate((element) => element.scrollTop);
export const scrollTo = (page: Page, top: number) =>
  page.locator("#reader").evaluate(
    (element, top) => new Promise<void>((resolve) => {
      if (element.scrollTop === top) return resolve();
      element.addEventListener("scroll", () => resolve(), { once: true });
      element.scrollTop = top;
    }), top);
/** Pixels between the top of the reading area and an element. */
export const topOf = (page: Page, selector: string) =>
  page.locator(selector).first().evaluate(
    (element) => element.getBoundingClientRect().top - document.querySelector("#reader")!.getBoundingClientRect().top,
  );
export const control = (page: Page, name: string) => page.locator("#controls").getByRole("button", { name, exact: true });
/** Whole pixels: WebKit cannot scroll by less. */
export const expectSamePlace = (actual: number, expected: number) => expect(Math.abs(actual - expected)).toBeLessThanOrEqual(1);
