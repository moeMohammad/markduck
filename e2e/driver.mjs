// The few WebDriver calls these tests need, straight to WebKitWebDriver.
// tauri-driver would only translate between the two, and would have to be compiled.
import { execFileSync, spawn } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, readlinkSync, realpathSync } from "node:fs";
import { createServer } from "node:net";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";

export const bin = realpathSync(process.env.MARKDUCK_BIN);
export const shots = new URL("./out/", import.meta.url).pathname;
mkdirSync(shots, { recursive: true });

export const folder = () => mkdtempSync(join(process.env.E2E_WORK, "t-"));

/** Waits until `check` returns something truthy, and returns that. */
export async function until(what, check, ms = 10_000) {
  const end = Date.now() + ms;
  let last;
  for (;;) {
    try {
      last = await check();
      if (last) return last;
    } catch (error) {
      last = error;
    }
    if (Date.now() > end) throw new Error(`timed out waiting for ${what}, last saw: ${last?.stack ?? JSON.stringify(last)}`);
    await sleep(25);
  }
}

async function freePort() {
  const server = createServer().listen(0, "127.0.0.1");
  await new Promise((resolve) => server.once("listening", resolve));
  const { port } = server.address();
  await new Promise((resolve) => server.close(resolve));
  return port;
}

/** Processes running the app, by their executable: names are cut short and shared. */
export const processes = () =>
  readdirSync("/proc").filter((pid) => {
    try {
      return /^\d+$/.test(pid) && readlinkSync(`/proc/${pid}/exe`) === bin;
    } catch {
      return false;
    }
  });

export class App {
  /** Starts the app with `args`, with settings of its own, and connects to its page. */
  static async start(t, args, { cwd = folder() } = {}) {
    const app = new App();
    app.home = folder();
    app.cwd = cwd;
    app.timing = join(app.home, "timing");
    app.env = {
      ...process.env,
      HOME: app.home,
      XDG_CONFIG_HOME: join(app.home, "config"),
      XDG_DATA_HOME: join(app.home, "data"),
      XDG_CACHE_HOME: join(app.home, "cache"),
      MARKDUCK_TIMING: app.timing,
      // What tauri-driver sets; without it the web view refuses to be automated.
      TAURI_WEBVIEW_AUTOMATION: "true",
    };
    const port = await freePort();
    app.base = `http://127.0.0.1:${port}`;
    app.driver = spawn("WebKitWebDriver", [`--port=${port}`], { env: app.env, cwd, stdio: ["ignore", "ignore", "pipe"] });
    app.log = "";
    app.driver.stderr.on("data", (data) => (app.log += data));
    t.after(() => app.stop(t));

    await until("the driver", () => fetch(`${app.base}/status`).then((r) => r.ok));
    const { sessionId } = await app.call("POST", "/session", {
      capabilities: { alwaysMatch: { "webkitgtk:browserOptions": { binary: bin, args } } },
    });
    app.session = `/session/${sessionId}`;
    await until("the window to be shown", () => existsSync(app.timing) && /shown/.test(readFileSync(app.timing, "utf8")));
    return app;
  }

  async stop(t) {
    if (!t.passed && this.session) await this.screenshot(`failed-${t.name}`).catch(() => {});
    if (this.session) await this.call("DELETE", this.session).catch(() => {});
    this.driver.kill();
    // The next test must not hand its files to this instance.
    for (const pid of processes()) process.kill(pid);
    await until("the app to end", () => processes().length === 0);
  }

  async call(method, path, body) {
    const response = await fetch(this.base + path, {
      method,
      headers: { "Content-Type": "application/json" },
      body: method === "POST" ? JSON.stringify(body ?? {}) : undefined,
      signal: AbortSignal.timeout(30_000),
    });
    const { value } = await response.json();
    if (!response.ok) throw new Error(`${method} ${path}: ${value.error}: ${value.message}\n${this.log}`);
    return value;
  }

  /** Runs a function in the page. It cannot see anything outside itself but `args`. */
  run(fn, ...args) {
    return this.call("POST", `${this.session}/execute/sync`, { script: `return (${fn}).apply(null, arguments)`, args });
  }

  text = () => this.run(() => document.querySelector("#reader").innerText);
  /** Names in the tab strip, as far as it can be seen: it is hidden with a single file. */
  tabs = () =>
    this.run(() =>
      [...document.querySelectorAll("#strip [role=tab]")].filter((tab) => tab.checkVisibility()).map((tab) => tab.innerText.trim()));
  waitForText = (text) => until(`the text “${text}”`, async () => (await this.text()).includes(text));

  async click(selector) {
    const element = await this.call("POST", `${this.session}/element`, { using: "css selector", value: selector });
    await this.call("POST", `${this.session}/element/${Object.values(element)[0]}/click`);
  }

  async clickButton(name) {
    const found = await this.run((name) => {
      const button = [...document.querySelectorAll("button")].find((b) => b.innerText.trim() === name && b.checkVisibility());
      button?.setAttribute("data-e2e", "");
      return !!button;
    }, name);
    if (!found) throw new Error(`no button “${name}”`);
    await this.click("[data-e2e]");
    await this.run(() => document.querySelector("[data-e2e]")?.removeAttribute("data-e2e"));
  }

  /** For example keys(ALT, LEFT): all pressed in order, then released. */
  async keys(...keys) {
    await this.call("POST", `${this.session}/actions`, {
      actions: [{
        type: "key",
        id: "keyboard",
        actions: [
          ...keys.map((value) => ({ type: "keyDown", value })),
          ...keys.toReversed().map((value) => ({ type: "keyUp", value })),
        ],
      }],
    });
  }

  /** Of the X screen rather than from WebDriver, to have what a person would see. */
  async screenshot(name) {
    await sleep(150); // one more frame on the screen
    execFileSync("import", ["-window", "root", join(shots, `${name.replace(/\W+/g, "-")}.png`)]);
  }

  /** Starts the binary once more, as a file manager would. Resolves with its exit code. */
  launchAgain(args, cwd = this.cwd) {
    const child = spawn(bin, args, { cwd, env: this.env, stdio: "ignore" });
    return new Promise((resolve, reject) => {
      child.on("exit", resolve);
      setTimeout(() => (child.kill(), reject(new Error("the second launch did not end"))), 15_000).unref();
    });
  }
}

export const CTRL = "\uE009";
export const ALT = "\uE00A";
export const LEFT = "\uE012";
export const RIGHT = "\uE014";
