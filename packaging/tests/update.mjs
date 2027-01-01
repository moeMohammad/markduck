// Lets an older MarkDuck update itself to a newer one, from a server on this
// computer, and restarts it. docs/testing.md has the commands.
//
//   packaging/tests/update.mjs build          make both, into packaging/out/update
//   packaging/tests/update.mjs build rpm deb  only these, on Linux
//   packaging/tests/update.mjs run <kind>     install the old one and watch
//
// Kinds: appimage, binary, rpm, deb (as root in a container), macos, windows.
// It installs MarkDuck on the computer it runs on, so it is meant for runners and
// containers.
import { execFileSync, spawn, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
  chmodSync, copyFileSync, cpSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync,
} from "node:fs";
import { createServer } from "node:http";
import { homedir, tmpdir } from "node:os";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";

const root = join(import.meta.dirname, "../..");
const out = join(root, "packaging/out/update");
const old = join(out, "old");
const fresh = join(out, "new");
const PORT = 18080;
const OLD = "0.9.0";
const sh = (command, args, options = {}) => execFileSync(command, args, { cwd: root, stdio: "inherit", ...options });
const tauri = (...args) => sh(process.execPath, ["node_modules/@tauri-apps/cli/tauri.js", ...args]);
const version = execFileSync(process.execPath, ["packaging/set-version.mjs", "--print"], { cwd: root, encoding: "utf8" }).trim();

const [mode, ...rest] = process.argv.slice(2);
const [kind] = rest;
// On Linux. Without the AppImage it is much quicker.
const bundles = rest.length ? rest : ["deb", "rpm", "binary", "appimage"];
function build() {
  rmSync(out, { recursive: true, force: true });
  for (const folder of [old, fresh]) mkdirSync(folder, { recursive: true });
  const key = join(out, "key");
  tauri("signer", "generate", "--ci", "-p", "test", "-w", key);
  const updater = {
    pubkey: readFileSync(`${key}.pub`, "utf8").trim(),
    endpoints: [`http://127.0.0.1:${PORT}/latest.json`],
    dangerousInsecureTransportProtocol: true,
  };
  // The two differ only in the version they believe to be.
  for (const [folder, override] of [[old, { version: OLD }], [fresh, {}]]) {
    const config = join(out, "config.json");
    writeFileSync(config, JSON.stringify({ ...override, plugins: { updater } }));
    const name = override.version ?? version;
    if (process.platform === "linux") {
      const profile = bundles.includes("appimage") ? "release" : "fast";
      sh("packaging/build-linux.sh", bundles, { env: { ...process.env, CONFIG: config, OUT: folder, VERSION: name, PROFILE: profile } });
    } else if (process.platform === "darwin") {
      tauri("build", "--config", config, "--bundles", "app", "--", "--profile", "fast");
      sh("tar", ["-czf", join(folder, `MarkDuck_${name}_universal.app.tar.gz`), "-C", "target/fast/bundle/macos", "MarkDuck.app"],
        { env: { ...process.env, COPYFILE_DISABLE: "1" } });
    } else {
      tauri("build", "--config", config, "--", "--profile", "fast");
      copyFileSync(join(root, `target/fast/bundle/nsis/MarkDuck_${name}_x64-setup.exe`), join(folder, `MarkDuck_${name}_x64-setup.exe`));
    }
  }
  sh(process.execPath, ["packaging/updates.mjs", fresh, version, "--public", `${key}.pub`, "--url", `http://127.0.0.1:${PORT}`], {
    env: { ...process.env, TAURI_SIGNING_PRIVATE_KEY: readFileSync(key, "utf8"), TAURI_SIGNING_PRIVATE_KEY_PASSWORD: "test" },
  });
}

async function run() {
  const work = mkdtempSync(join(tmpdir(), "markduck update "));
  const system = systems[kind](work);
  const screenshots = join(root, "packaging/out/tests/update", kind);
  mkdirSync(screenshots, { recursive: true });
  const document = join(work, "a b.md");
  writeFileSync(document, "# Updating\n\nThis window belongs to a test.\n");

  const requests = [];
  const downloads = () => requests.filter((url) => url !== "/latest.json").length;
  const server = createServer((request, response) => {
    requests.push(request.url);
    const file = join(fresh, request.url.slice(1));
    if (!readdirSync(fresh).includes(request.url.slice(1))) return void response.writeHead(404).end();
    response.end(readFileSync(file));
  }).listen(PORT, "127.0.0.1");

  const hash = () => existsSync(system.program) && createHash("sha256").update(readFileSync(system.program)).digest("hex");
  const until = async (what, seconds, condition) => {
    const end = Date.now() + seconds * 1000;
    while (Date.now() < end) {
      try {
        if (await condition()) return console.log(`ok: ${what}`);
      } catch { /* Not yet. */ }
      await sleep(250);
    }
    system.screenshot(join(screenshots, "failure.png"));
    console.error(`requests: ${requests.join(" ") || "none"}`);
    throw new Error(`FAIL: ${what}`);
  };

  try {
    system.install(old);
    const before = hash();
    if (!before) throw new Error(`nothing installed as ${system.program}`);
    system.start(document);
    await until("the old version looks for an update", 60, () => requests.includes("/latest.json"));
    if (system.asks) {
      await sleep(2000);
      if (downloads() || hash() !== before) throw new Error("FAIL: installed without being asked");
      await system.chooseUpdate(document); // "Install version …"
    }
    await until("it downloads the new one", 60, () => downloads() === 1);
    if (!system.atExit) await until("the program is replaced", 60, () => hash() && hash() !== before);
    await sleep(3000);
    system.screenshot(join(screenshots, "ready.png"));
    const first = system.pids();
    if (first.length !== 1) throw new Error(`FAIL: ${first.length} processes`);

    await system.chooseUpdate(document); // "Restart to use version …"
    await until("it starts again as another process", 90, () => {
      const now = system.pids();
      return now.length === 1 && now[0] !== first[0];
    });
    await until("with the new program", 5, () => hash() !== before);
    await until("and the same file", 30, () => system.title().includes("a b.md"));
    await sleep(6000); // Past its own first look.
    system.screenshot(join(screenshots, "restarted.png"));
    if (downloads() !== 1) throw new Error("FAIL: the new version downloaded itself again");
    console.log("OK");
  } finally {
    system.stop();
    server.close();
  }
}

function linux(prepare, extra = {}) {
  return (work) => {
    const output = (command, ...args) => spawnSync(command, args, { encoding: "utf8" }).stdout?.trim() ?? "";
    const { program, install } = prepare(work);
    return {
      program, install,
      start: (file) => spawn(program, [file], { stdio: "inherit", detached: true }).unref(),
      // In an AppImage the name also belongs to its runtime, which has children of its own.
      pids: () => output("pgrep", "-x", "markduck").split("\n").filter(Boolean),
      title: () => output("xdotool", "search", "--onlyvisible", "--name", ".md").split("\n")
        .map((id) => output("xdotool", "getwindowname", id)).join("\n"),
      async chooseUpdate() {
        const id = output("xdotool", "search", "--onlyvisible", "--name", ".md").split("\n")[0];
        const geometry = output("xdotool", "getwindowgeometry", "--shell", id);
        const width = Number(/WIDTH=(\d+)/.exec(geometry)[1]);
        sh("xdotool", ["windowfocus", "--sync", id, "mousemove", "--window", id, String(width - 30), "30", "sleep", "0.5", "click", "1", "sleep", "0.5", "key", "Return"]);
      },
      screenshot: (file) => spawnSync("import", ["-window", "root", file]),
      stop: () => spawnSync("pkill", ["-x", "markduck"]),
      ...extra,
    };
  };
}

/** There is no desktop to ask for a password. We are root already. */
function fakePkexec(work) {
  const bin = join(work, "bin");
  mkdirSync(bin);
  writeFileSync(join(bin, "pkexec"), '#!/bin/sh\nexec "$@"\n', { mode: 0o755 });
  process.env.PATH = `${bin}:${process.env.PATH}`;
}

const windows = (script) => execFileSync("powershell", ["-NoProfile", "-Command", script], { encoding: "utf8" }).trim();
const osascript = (...lines) => execFileSync("osascript", lines.flatMap((line) => ["-e", line]), { encoding: "utf8" }).trim();

const systems = {
  appimage: linux((work) => {
    const program = join(work, "MarkDuck.AppImage");
    return {
      program,
      install(folder) {
        copyFileSync(join(folder, `MarkDuck_${OLD}_x86_64.AppImage`), program);
        chmodSync(program, 0o755);
      },
    };
  }),
  binary: linux((work) => {
    const prefix = join(work, "local");
    return {
      program: join(prefix, "bin/markduck"),
      install(folder) {
        sh("tar", ["-xzf", join(folder, `MarkDuck_${OLD}_x86_64.tar.gz`), "-C", work, "markduck"]);
        mkdirSync(join(prefix, "share/markduck"), { recursive: true });
        mkdirSync(join(prefix, "bin"));
        cpSync(join(work, "markduck"), join(prefix, "bin/markduck"));
        cpSync(join(root, "src-tauri/linux/package/binary"), join(prefix, "share/markduck/package"));
      },
    };
  }),
  rpm: linux((work) => ({
    program: "/usr/bin/markduck",
    install(folder) {
      fakePkexec(work);
      sh("rpm", ["-U", "--nosignature", join(folder, `MarkDuck_${OLD}_x86_64.rpm`)]);
    },
  }), { asks: true }),
  deb: linux((work) => ({
    program: "/usr/bin/markduck",
    install(folder) {
      fakePkexec(work);
      sh("apt-get", ["install", "-y", join(folder, `MarkDuck_${OLD}_amd64.deb`)]);
    },
  }), { asks: true }),

  macos: () => ({
    program: "/Applications/MarkDuck.app/Contents/MacOS/markduck",
    install: (folder) => sh("tar", ["-xzf", join(folder, `MarkDuck_${OLD}_universal.app.tar.gz`), "-C", "/Applications"]),
    start: (file) => sh("open", ["-a", "/Applications/MarkDuck.app", file]),
    pids: () => (spawnSync("pgrep", ["-x", "markduck"], { encoding: "utf8" }).stdout ?? "").trim().split("\n").filter(Boolean),
    title: () => osascript('tell application "System Events" to get name of windows of process "markduck"'),
    // GitHub's Macs let no script click. So this is the end of the app, and then the
    // command from updates.rs; the menu entry itself stays untested here.
    async chooseUpdate(file) {
      osascript('quit app "MarkDuck"');
      while (this.pids().length) await sleep(200);
      sh("/usr/bin/open", ["-n", "-a", "/Applications/MarkDuck.app", file]);
    },
    screenshot: (file) => spawnSync("screencapture", ["-x", file]),
    stop: () => spawnSync("pkill", ["-x", "markduck"]),
  }),

  windows: () => ({
    atExit: true,
    program: join(process.env.LOCALAPPDATA ?? homedir(), "MarkDuck/markduck.exe"),
    install: (folder) => sh(join(folder, `MarkDuck_${OLD}_x64-setup.exe`), ["/S"]),
    start(file) {
      spawn(this.program, [file], { stdio: "ignore", detached: true }).unref();
    },
    pids: () => windows("(Get-Process markduck -ErrorAction Ignore).Id").split(/\s+/).filter(Boolean),
    title: () => windows("(Get-Process markduck).MainWindowTitle"),
    async chooseUpdate() {
      windows(`
        Add-Type @'
          using System; using System.Runtime.InteropServices;
          public static class U {
            public struct R { public int Left, Top, Right, Bottom; }
            [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out R r);
            [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h, ref R r);
            [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
            [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
            [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint x, uint y, uint d, IntPtr e);
          }
'@
        $h = (Get-Process markduck).MainWindowHandle
        $size = New-Object U+R; [U]::GetClientRect($h, [ref] $size) | Out-Null
        $at = New-Object U+R; [U]::ClientToScreen($h, [ref] $at) | Out-Null
        [U]::SetForegroundWindow($h) | Out-Null
        [U]::SetCursorPos($at.Left + $size.Right - 30, $at.Top + 30) | Out-Null
        Start-Sleep 1
        [U]::mouse_event(2, 0, 0, 0, 0); [U]::mouse_event(4, 0, 0, 0, 0)
        Start-Sleep 1
        Add-Type -AssemblyName System.Windows.Forms
        [Windows.Forms.SendKeys]::SendWait('{ENTER}')`);
    },
    screenshot: (file) => windows(`
      Add-Type -AssemblyName System.Windows.Forms, System.Drawing
      $area = [Windows.Forms.SystemInformation]::VirtualScreen
      $bitmap = [Drawing.Bitmap]::new($area.Width, $area.Height)
      [Drawing.Graphics]::FromImage($bitmap).CopyFromScreen($area.Location, [Drawing.Point]::Empty, $area.Size)
      $bitmap.Save('${file}')`),
    stop: () => spawnSync("taskkill", ["/F", "/IM", "markduck.exe"]),
  }),
};

if (mode === "build") build();
else if (mode === "run") await run();
else throw new Error("usage: update.mjs build [<kind>…] | run <kind>");
