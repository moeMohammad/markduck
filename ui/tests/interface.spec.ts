import { control, expect, scrollTo, scrollTop, test, topOf, expectSamePlace } from "./app";
import { calls, emit } from "./backend";
import { long, readme } from "./fixtures";

test("the menu holds exactly what it should, and works from the keyboard", async ({ start }) => {
  const page = await start({ documents: [readme] });
  await control(page, "Menu").focus();
  await page.keyboard.press("Enter");
  const menu = page.getByRole("menu");
  await expect(menu.getByRole("menuitem")).toHaveText([
    "OpenCtrl+O", "FindCtrl+F", "PrintCtrl+P", "Open in editorCtrl+E", "Change editor", "−", "100%", "+", "Clear recent files", "About",
  ]);
  await expect(menu.getByRole("menuitem").first()).toBeFocused();
  await page.keyboard.press("ArrowUp");
  await expect(menu.getByRole("menuitem", { name: "About" })).toBeFocused();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await expect(page.locator("#find-input")).toBeFocused();
  await expect(menu).toBeHidden();
  await control(page, "Menu").click();
  await page.keyboard.press("Escape");
  await expect(menu).toBeHidden();
  await control(page, "Menu").click();
  await page.locator(".doc h1").click();
  await expect(menu).toBeHidden();
});

test("an update waits in the menu and can be switched off", async ({ start }) => {
  const next = { version: "9.1.0", installed: true };
  const settings = { textSize: 100, recent: [], editor: null, fileManager: null };
  const page = await start({ documents: [readme], settings: { updates: { automatic: true, next: null } } });
  await expect(control(page, "Menu")).not.toHaveClass(/has-update/);
  await emit(page, "settings_changed", { ...settings, updates: { automatic: true, next } });
  // Nothing but the dot: no toast, no dialog, nothing that moves the text.
  await expect(page.locator("#toast")).toBeHidden();
  await control(page, "Menu, update available").click();
  await expect(page.getByRole("menuitem").first()).toHaveText("Restart to use version 9.1.0");
  await expect(page.getByRole("menuitem").first()).toBeFocused();
  await page.keyboard.press("Enter");
  expect(await calls(page, "restart")).toHaveLength(1);

  await emit(page, "settings_changed", { ...settings, updates: { automatic: true, next: { ...next, installed: false } } });
  await control(page, "Menu, update available").click();
  await page.getByRole("menuitem", { name: "Install version 9.1.0" }).click();
  await expect(page.locator("#toast")).toHaveText("Version 9.1.0 is installed. It runs from the next start on.");
  expect(await calls(page, "install_update")).toHaveLength(1);

  await control(page, "Menu, update available").click();
  await page.getByRole("menuitemcheckbox", { name: "Update automatically", checked: true }).click();
  expect((await calls(page, "set_automatic_updates"))[0]!.args).toEqual({ on: false });
});

test("macOS writes its shortcuts its own way", async ({ start }) => {
  const page = await start({ documents: [readme], platform: "macos" });
  await control(page, "Menu").click();
  await expect(page.getByRole("menuitem", { name: "Open", exact: true })).toHaveText("Open⌘O");
  await page.keyboard.press("Escape");
  // One key press that arrives as a key event and through the menu bar counts once.
  await page.evaluate(() => {
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "o", code: "KeyO", metaKey: true, shiftKey: true, cancelable: true }));
    (window as any).mock.emit("menu", { command: "outline" });
  });
  await expect(page.locator("#outline")).toBeVisible();
});

test("the file manager entry only exists for the AppImage", async ({ start }) => {
  const page = await start({ documents: [readme], settings: { fileManager: { registered: true, offer: false } } });
  await control(page, "Menu").click();
  await page.getByRole("menuitem", { name: "Remove from file manager" }).click();
  await expect.poll(async () => (await calls(page, "set_file_manager")).map((call) => call.args.registered)).toEqual([false]);
});

test("text size", async ({ start }) => {
  const page = await start({ documents: [readme], settings: { textSize: 125 } });
  const size = () => page.locator(".doc > p").first().evaluate((element) => parseFloat(getComputedStyle(element).fontSize));
  expect(await size()).toBeCloseTo(21.25);
  await page.keyboard.press("Control+0");
  expect(await size()).toBe(17);
  await page.keyboard.press("Control+-");
  expect(await size()).toBeCloseTo(15.3);
  await control(page, "Menu").click();
  await page.getByRole("menuitem", { name: "Larger text" }).click();
  await expect(page.getByRole("menuitem", { name: "Reset text size" })).toHaveText("100%");
  await expect.poll(async () => (await calls(page, "set_text_size")).at(-1)?.args.percent).toBe(100);
});

test("the outline lists headings, follows the reader and jumps", async ({ start }) => {
  const page = await start({ documents: [long(30)] });
  await expect(page.locator("#outline")).toBeHidden();
  await page.keyboard.press("Control+Shift+O");
  const outline = page.getByRole("complementary", { name: "Outline" });
  await expect(outline.getByRole("button")).toHaveCount(31);
  await scrollTo(page, 3000);
  const current = outline.locator('[aria-current="location"]');
  await expect(current).toHaveCount(1);
  await expect(current).not.toHaveText("Long document");
  await expect(current).toBeInViewport();
  await outline.getByRole("button", { name: "Section 12" }).click();
  expectSamePlace(await topOf(page, "#md-section-12"), 28);
  await expect(current).toHaveText("Section 12");
  await page.keyboard.press("Alt+ArrowLeft");
  expect(await scrollTop(page)).toBeCloseTo(3000, -1);
  await page.keyboard.press("Escape");
  await expect(outline).toBeHidden();
});

test("a wide window makes room for the outline, a narrow one is overlaid", async ({ start }) => {
  const page = await start({ documents: [long(10)] });
  const width = () => page.locator("#reader").evaluate((element) => element.clientWidth);
  await page.setViewportSize({ width: 1200, height: 800 });
  const wide = await width();
  await page.keyboard.press("Control+Shift+O");
  expect(await width()).toBeLessThan(wide - 200);
  await page.setViewportSize({ width: 600, height: 800 });
  expect(await width()).toBeGreaterThan(560);
  await page.getByRole("button", { name: "Section 4" }).click();
  await expect(page.locator("#outline")).toBeHidden();
  await page.keyboard.press("Control+Shift+O");
  await page.mouse.click(40, 400);
  await expect(page.locator("#outline")).toBeHidden();
});

test("without headings there is no outline button", async ({ start }) => {
  const page = await start({ documents: [{ html: "<p>Plain</p>" }] });
  await expect(control(page, "Outline")).toBeHidden();
  await page.keyboard.press("Control+Shift+O");
  await expect(page.locator("#outline")).toBeHidden();
});

test("the buttons fade while reading on and return on scrolling up, pointer or focus", async ({ start }) => {
  const page = await start({ documents: [long(40)] });
  const shown = () => page.locator("#controls").evaluate((element) => getComputedStyle(element).opacity);
  await page.mouse.move(400, 600);
  await page.mouse.wheel(0, 600);
  await expect.poll(shown).toBe("0");
  await page.mouse.wheel(0, -200);
  await expect.poll(shown).toBe("1");
  await page.mouse.wheel(0, 400);
  await expect.poll(shown).toBe("0");
  await page.mouse.move(400, 20);
  await expect.poll(shown).toBe("1");
  await page.mouse.move(400, 600);
  await expect.poll(shown).toBe("0");
  await control(page, "Menu").focus();
  await expect.poll(shown).toBe("1");
});

test("vim keys and the usual ones scroll", async ({ start }) => {
  const page = await start({ documents: [long(40)] });
  const press = async (key: string) => {
    await page.keyboard.press(key);
    await page.waitForTimeout(20);
    return scrollTop(page);
  };
  const one = await press("j");
  expect(one).toBeGreaterThan(30);
  expect(await press("k")).toBe(0);
  const half = await press("d");
  expect(half).toBeGreaterThan(300);
  expect(await press("u")).toBe(0);
  expect(await press("Shift+G")).toBeGreaterThan(5000);
  await press("g");
  expect(await press("g")).toBe(0);
  expect(await press("Space")).toBeGreaterThan(half);
  expect(await press("Home")).toBe(0);
  // In the find bar the same keys are letters.
  await page.keyboard.press("/");
  await page.keyboard.type("jkdugG");
  await expect(page.locator("#find-input")).toHaveValue("jkdugG");
  expect(await scrollTop(page)).toBe(0);
});

test("commands reach Rust", async ({ start }) => {
  const page = await start({ documents: [readme] });
  for (const key of ["o", "e", "r"]) await page.keyboard.press(`Control+${key}`);
  await emit(page, "menu", { command: "change_editor" });
  await expect.poll(async () => (await calls(page)).map((call) => call.command)).toEqual(
    expect.arrayContaining(["open_dialog", "open_in_editor", "reload", "choose_editor"]),
  );
});

test("about", async ({ start }) => {
  const page = await start({ documents: [readme] });
  await emit(page, "menu", { command: "about" });
  const dialog = page.getByRole("dialog", { name: "MarkDuck" });
  await expect(dialog).toContainText("Version 1.0.0");
  await dialog.getByRole("link").click();
  expect((await calls(page, "follow_link"))[0]!.args.href).toBe("https://github.com/moeMohammad/markduck");
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
});

test("remote images: a quiet line, one click, singular and plural", async ({ start }) => {
  const image = '<p><span class="md-remote-image" data-src="https://example.com/a.png">A chart</span></p>';
  const page = await start({
    documents: [{ html: image + image, remoteImages: 2 }, { html: image, remoteImages: 1, name: "one.md" }],
  });
  const line = page.locator(".notice-images");
  await expect(line).toHaveText("2 remote images blocked · Load images");
  await page.locator(".md-remote-image").first().hover();
  await expect(page.locator("#link-target")).toHaveText("https://example.com/a.png");
  await page.getByRole("button", { name: "Load images" }).click();
  await expect(line).toHaveCount(0);
  await expect(page.locator(".doc img")).toHaveCount(2);
  await page.keyboard.press("Control+2");
  await expect(line).toHaveText("1 remote image blocked · Load images");
});

test("notices from the core are shown", async ({ start }) => {
  const page = await start({ documents: [{ html: "<p>x</p>", notices: ["Some characters could not be read."] }] });
  await expect(page.locator(".notice")).toHaveText("Some characters could not be read.");
});

test("the empty screen: open, recent files, the offer", async ({ start }) => {
  const recent = Array.from({ length: 7 }, (_, i) => ({ path: `/home/me/${i}/n${i}.md`, name: `n${i}.md`, folder: `/home/me/${i}` }));
  const page = await start({ settings: { recent, fileManager: { registered: false, offer: true } } });
  await expect(page.getByText("Drop a Markdown file here")).toBeVisible();
  await expect(page.locator(".duck svg")).toBeVisible();
  await expect(page.locator(".recent button")).toHaveCount(5);
  await page.getByRole("button", { name: "Open", exact: true }).click();
  await page.locator(".recent button").nth(1).click();
  await page.getByRole("button", { name: "Not now" }).click();
  await expect(page.locator(".offer")).toBeHidden();
  const commands = await calls(page);
  expect(commands.find((call) => call.command === "open_paths")!.args.paths).toEqual(["/home/me/1/n1.md"]);
  expect(commands.map((call) => call.command)).toEqual(expect.arrayContaining(["open_dialog", "dismiss_file_manager_offer"]));
  await emit(page, "settings_changed", { textSize: 100, recent: [], editor: null, fileManager: null, updates: null });
  await expect(page.locator(".recent")).toBeHidden();
});

test("problems: retry, and open anyway", async ({ start }) => {
  const page = await start({
    documents: [
      { name: "gone.md", problem: { kind: "missing", message: "gone.md no longer exists." } },
      { name: "big.md", problem: { kind: "large", message: "big.md is 31 MB, which may take a while to show." } },
    ],
  });
  await page.evaluate(() => ((window as any).mock.onReload = (current: any, force: boolean) =>
    current.problem.kind === "large" && !force ? current : { ...current, problem: null, html: "<p>There it is</p>" }));
  await expect(page.getByRole("alert")).toHaveText("gone.md no longer exists.");
  await page.getByRole("button", { name: "Retry" }).click();
  await expect(page.locator(".doc")).toHaveText("There it is");
  await page.keyboard.press("Control+2");
  await page.getByRole("button", { name: "Open anyway" }).click();
  await expect(page.locator(".doc")).toHaveText("There it is");
  expect((await calls(page, "reload")).map((call) => call.args.force)).toEqual([false, true]);
});

test("dragging files over the window shows where they will land", async ({ start }) => {
  const page = await start();
  await emit(page, "drag", { over: true });
  await expect(page.locator("#drop")).toBeVisible();
  await emit(page, "drag", { over: false });
  await expect(page.locator("#drop")).toBeHidden();
});

test("the context menu is our own, except in the find bar", async ({ start }) => {
  const page = await start({ documents: [readme] });
  await page.locator(".doc > p").first().click({ button: "right" });
  await expect(page.locator(".context-menu").getByRole("menuitem")).toHaveText(["Select all"]);
  await page.getByRole("menuitem", { name: "Select all" }).click();
  expect(await page.evaluate(() => getSelection()!.toString())).toContain("Harbours");
  await page.getByRole("link", { name: "harmonic constituents" }).click({ button: "right" });
  await expect(page.locator(".context-menu").getByRole("menuitem")).toHaveText([
    "Open link", "Open link in new tab", "Copy link address", "Copy", "Select all",
  ]);
  await page.getByRole("menuitem", { name: "Copy link address" }).click();
  expect((await calls(page, "copy_text"))[0]!.args.text).toBe("docs/constituents.md");
});
