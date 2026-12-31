import { execFileSync } from "node:child_process";
import { readdirSync } from "node:fs";
import { expect, test } from "./app";

/**
 * The real core on the hostile documents: opening one must not run code or contact a server.
 * Needs the renderer: `cargo build -p markduck-core --example render`, then
 * `MARKDUCK_RENDER=target/debug/examples/render`.
 */
const render = process.env.MARKDUCK_RENDER;
const folder = "fixtures/hostile";

test.skip(!render, "MARKDUCK_RENDER is not set");

for (const name of render ? readdirSync(folder).filter((file) => file.endsWith(".md")) : []) {
  test(name, async ({ start }) => {
    const html = execFileSync(render!, [`${folder}/${name}`], { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] })
      // Local pictures come from Rust, which is not here.
      .replaceAll("mdimg://", "data:,");
    const page = await start({
      documents: [{ name, html, hasMath: html.includes("md-math"), hasMermaid: html.includes("md-mermaid") }],
    });
    let dialogs = 0;
    page.on("dialog", (dialog) => (dialogs++, void dialog.dismiss()));
    await expect(page.locator(".md-mermaid:not(.md-mermaid-blocked) > pre:only-child")).toHaveCount(0);
    await page.locator("details").evaluateAll((all) => all.forEach((details) => ((details as HTMLDetailsElement).open = true)));
    // Touch everything that could react.
    await page.locator(".doc *").evaluateAll((all) => {
      for (const element of all) {
        for (const type of ["click", "mouseover", "focus", "error", "load"]) element.dispatchEvent(new Event(type, { bubbles: true, cancelable: true }));
      }
    });
    await page.waitForTimeout(100);
    expect(dialogs).toBe(0);
    expect(page.url()).toMatch(/^http:\/\/localhost:4173\/$/);
    // The app's own parts are still in charge of themselves.
    await expect(page.locator("#reader")).toHaveCount(1);
    await expect(page.locator("#controls")).toHaveCount(1);
  });
}
