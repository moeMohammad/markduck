import assert from "node:assert/strict";
import { appendFileSync, copyFileSync, mkdirSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import { setTimeout as sleep } from "node:timers/promises";
import { ALT, App, CTRL, folder, LEFT, processes, RIGHT, until } from "./driver.mjs";

test("opens the file named on the command line", async (t) => {
  const cwd = folder();
  writeFileSync(join(cwd, "a.md"), "# Ducks\n\nThey **quack**.\n");
  const app = await App.start(t, ["a.md"], { cwd });
  await app.waitForText("They quack.");
  assert.equal(await app.run(() => document.querySelector("#reader strong").textContent), "quack");
  assert.deepEqual(await app.tabs(), [], "no tab strip with a single file");
  await app.screenshot("single file");
});

test("starts with the empty screen", async (t) => {
  const app = await App.start(t, []);
  await app.waitForText("Drop a Markdown file here");
  await app.screenshot("empty screen");
});

test("explains a file that is not there", async (t) => {
  const app = await App.start(t, ["missing.md"]);
  await app.waitForText("Retry");
  await app.screenshot("missing file");
});

test("live reload: direct write, replaced file, deletion and return", async (t) => {
  const cwd = folder();
  const file = join(cwd, "live.md");
  const paragraphs = Array.from({ length: 80 }, (_, i) => `Paragraph ${i}\n`).join("\n");
  writeFileSync(file, `# Live\n\n${paragraphs}`);
  const app = await App.start(t, [file], { cwd });
  await app.waitForText("Paragraph 79");
  await app.run(() => (document.querySelector("#reader h1").dataset.same = "yes"));

  let before = Date.now();
  appendFileSync(file, "\nWritten in place.\n");
  await app.waitForText("Written in place.");
  t.diagnostic(`in-place write visible after ${Date.now() - before} ms`);

  // What Vim and most editors do.
  writeFileSync(`${file}~`, readFileSync(file, "utf8").replace("Written in place.", "Renamed over."));
  before = Date.now();
  renameSync(`${file}~`, file);
  await app.waitForText("Renamed over.");
  t.diagnostic(`rename visible after ${Date.now() - before} ms`);
  assert.equal(await app.run(() => document.querySelector("#reader h1").dataset.same), "yes", "unchanged parts stay");

  const goneShown = () => app.run(() => document.querySelector("#gone").checkVisibility());
  rmSync(file);
  await until("the notice", goneShown);
  await app.waitForText("Renamed over.");
  await app.screenshot("deleted file");

  writeFileSync(file, "# Back\n\nIt returned.\n");
  await app.waitForText("It returned.");
  await until("the notice to go", async () => !(await goneShown()));
  appendFileSync(file, "\nStill watched.\n");
  await app.waitForText("Still watched.");
});

test("follows a link to another document, back and forward", async (t) => {
  const cwd = folder();
  mkdirSync(join(cwd, "docs"));
  writeFileSync(join(cwd, "a.md"), "# First\n\n[go on](docs/b%20c.md#there)\n");
  writeFileSync(join(cwd, "docs", "b c.md"), `# Second\n\n${"filler\n\n".repeat(100)}## There\n\nThe place.\n\n${"more\n\n".repeat(100)}`);
  const app = await App.start(t, ["a.md"], { cwd });
  await app.waitForText("go on");
  await app.click("#reader a");
  await app.waitForText("The place.");
  await until("the heading to be at the top", () =>
    app.run(() => {
      const heading = [...document.querySelectorAll("#reader h2")].find((h) => h.textContent === "There");
      const { top } = heading.getBoundingClientRect();
      return top >= 0 && top < innerHeight / 3;
    }));
  assert.deepEqual(await app.tabs(), [], "same tab");
  await app.keys(ALT, LEFT);
  await app.waitForText("go on");
  await app.keys(ALT, RIGHT);
  await app.waitForText("The place.");
});

test("a second launch adds a tab, closing the last one ends the app", async (t) => {
  const cwd = folder();
  const elsewhere = folder();
  writeFileSync(join(cwd, "a.md"), "First document\n");
  writeFileSync(join(elsewhere, "b.md"), "Second document\n");
  writeFileSync(join(elsewhere, "c.md"), "Third document\n");
  const app = await App.start(t, ["a.md"], { cwd });
  await app.waitForText("First document");
  const [first] = processes();

  // Relative to the folder of the second launch, not of the running app.
  assert.equal(await app.launchAgain(["b.md", "c.md"], elsewhere), 0);
  await app.waitForText("Second document");
  const tabs = await until("three tabs", async () => (await app.tabs()).length === 3 && app.tabs());
  assert.match(tabs.join(), /a\.md.*b\.md.*c\.md/s);
  assert.deepEqual(processes(), [first]);
  await app.screenshot("three tabs");

  assert.equal(await app.launchAgain([join(cwd, "a.md")]), 0);
  await app.waitForText("First document");
  assert.equal((await app.tabs()).length, 3, "an open file is not opened twice");

  await app.keys(CTRL, "w");
  await until("two tabs", async () => (await app.tabs()).length === 2);
  await app.keys(CTRL, "w");
  await until("no strip", async () => (await app.tabs()).length === 0);
  // The page can go before it answers the driver.
  await app.keys(CTRL, "w").catch(() => {});
  await until("the process to end", () => processes().length === 0, 5000);
});

test("math and diagrams are drawn under the shipped security policy", async (t) => {
  const cwd = folder();
  copyFileSync("packaging/tests/sample.md", join(cwd, "sample.md"));
  copyFileSync("packaging/tests/sample.png", join(cwd, "sample.png"));
  const app = await App.start(t, ["sample.md"], { cwd });

  await until("math", () => app.run(() => document.querySelectorAll("#reader .katex-html").length === 2));
  const math = await until("KaTeX's fonts", () =>
    app.run(() => {
      const fonts = [...document.fonts].filter((f) => f.status === "loaded").map((f) => f.family);
      // Superscripts are placed by inline styles, which a wrong policy drops.
      const raised = document.querySelector("#reader .katex-html .vlist > span");
      return fonts.some((f) => f.includes("KaTeX")) && { top: getComputedStyle(raised).top };
    }));
  assert.match(math.top, /^-\d/);

  const diagram = await until("a diagram", () =>
    app.run(() => {
      const svg = document.querySelector("#reader .md-mermaid svg");
      const box = svg?.querySelector(".node rect");
      return box && {
        width: svg.getBoundingClientRect().width,
        text: svg.textContent,
        fill: getComputedStyle(box).fill,
      };
    }));
  assert.ok(diagram.width > 100, `diagram is ${diagram.width} px wide`);
  assert.match(diagram.text, /Open.*Read/s);
  // Black is what a shape gets when the diagram's own style sheet was refused.
  assert.notEqual(diagram.fill, "rgb(0, 0, 0)");

  const image = await until("the local image", () =>
    app.run(() => document.querySelector("#reader img[alt='A yellow square']").naturalWidth));
  assert.equal(image, 48);
  await sleep(300);
  await app.screenshot("math and diagram");
});
