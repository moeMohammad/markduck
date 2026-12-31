// Opening a document must never run code or contact a server. The server here is
// a listener of our own that notes every connection, whatever is sent over it.
import assert from "node:assert/strict";
import { mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { createServer } from "node:net";
import { join } from "node:path";
import { test } from "node:test";
import { setTimeout as sleep } from "node:timers/promises";
import { App, folder, until } from "./driver.mjs";

const PIXEL = Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==", "base64");

async function listener(t) {
  const requests = [];
  const server = createServer((socket) => {
    const entry = { path: "(connected)" };
    requests.push(entry);
    socket.on("error", () => {});
    socket.once("data", (data) => {
      entry.path = data.toString("latin1").match(/^[A-Z]+ (\S+)/)?.[1] ?? "(not HTTP)";
      socket.end(Buffer.concat([
        Buffer.from(`HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nContent-Length: ${PIXEL.length}\r\nConnection: close\r\n\r\n`),
        PIXEL,
      ]));
    });
  }).listen(0, "127.0.0.1");
  await new Promise((resolve) => server.once("listening", resolve));
  t.after(() => server.close());
  const host = `127.0.0.1:${server.address().port}`;
  // Proof that silence later on means something.
  await fetch(`http://${host}/control`).then((r) => r.arrayBuffer());
  assert.deepEqual(requests.splice(0).map((r) => r.path), ["/control"]);
  return { host, paths: () => requests.map((r) => r.path) };
}

/** Everything that could react is touched, then given time to do harm. */
async function provoke(app) {
  // Diagrams first: their libraries arrive late, and they are the likeliest to load something.
  await until("the diagrams to settle", () =>
    app.run(() => !document.querySelector(".md-mermaid:not(.md-mermaid-blocked) > pre:only-child")), 20_000);
  await app.run(() => {
    for (const details of document.querySelectorAll("details")) details.open = true;
    for (const element of document.querySelectorAll("#reader *")) {
      for (const type of ["mouseover", "mouseenter", "focus", "error", "load", "toggle", "animationstart"]) {
        element.dispatchEvent(new Event(type, { bubbles: true, cancelable: true }));
      }
    }
    const reader = document.querySelector("#reader");
    for (const box of [reader, document.scrollingElement]) box.scrollTo(0, box.scrollHeight);
  });
  await sleep(1000);
}

const own = (host) => `# Every way to reach out

![markdown](http://${host}/markdown.png)
![relative protocol](//${host}/protocol.png)
![reference][ref]

[ref]: http://${host}/reference.png

<img src="http://${host}/img.png" alt="img">
<img src="local.png" srcset="http://${host}/srcset-1x.png 1x, http://${host}/srcset-2x.png 2x">
<picture><source srcset="http://${host}/picture.png"><img src="local.png"></picture>
<img src=x onerror="window.pwned='onerror';new Image().src='http://${host}/onerror'">

<link rel="stylesheet" href="http://${host}/style.css">
<link rel="prefetch" href="http://${host}/prefetch">
<link rel="preconnect" href="http://${host}/">
<link rel="preload" as="image" href="http://${host}/preload.png">
<link rel="icon" href="http://${host}/icon.png">
<meta http-equiv="refresh" content="0;url=http://${host}/refresh">
<base href="http://${host}/">
<style>@import url(http://${host}/import.css); body { background: url(http://${host}/style.png) }</style>
<div style="background: url(http://${host}/inline.png)">styled</div>
<p style="list-style-image: url('http://${host}/list.png')">styled</p>

<script>window.pwned = "script"; fetch("http://${host}/script")</script>
<script src="http://${host}/script.js"></script>
<svg onload="window.pwned='svg'"><image href="http://${host}/svg.png"/><use href="http://${host}/use.svg#a"/><script>window.pwned="svg script"</script><style>@import url(http://${host}/svg.css);</style></svg>
<iframe src="http://${host}/iframe"></iframe><iframe srcdoc="<script>parent.pwned='srcdoc'</script>"></iframe>
<object data="http://${host}/object"></object><embed src="http://${host}/embed">
<video src="http://${host}/video" poster="http://${host}/poster.png" autoplay></video>
<audio src="http://${host}/audio" autoplay></audio>
<form action="http://${host}/form"><input type="image" src="http://${host}/input.png"><button autofocus onfocus="window.pwned='focus'">x</button></form>
<table background="http://${host}/table.png"><tr><td background="http://${host}/cell.png">cell</td></tr></table>
<a href="http://${host}/link" ping="http://${host}/ping">a link nobody clicks</a>
<math><mtext><img src="http://${host}/math.png"></mtext></math>
<details ontoggle="window.pwned='toggle'"><summary>s</summary><img src="http://${host}/details.png"></details>

![local picture that wants more](evil.svg)

$\\includegraphics{http://${host}/tex.png}$ $\\htmlStyle{background:url(http://${host}/tex-style.png)}{x}$ $\\href{javascript:window.pwned='tex'}{x}$

\`\`\`mermaid
flowchart LR
  A["<img src='http://${host}/mermaid.png'>"] --> B
\`\`\`

\`\`\`mermaid
%%{init: {"securityLevel": "loose", "themeCSS": "* { background: \\\\75rl(//${host}/theme.png) }"}}%%
flowchart LR
  A["<img src=x onerror=window.pwned='mermaid'>"] --> B
  click A call alert(1)
\`\`\`

\`\`\`mermaid
flowchart LR
  A --> B
  style A fill:url(#a),background:u\\rl(//${host}/node.png)
\`\`\`
`;

test("a hostile document runs nothing and contacts nobody until images are allowed", async (t) => {
  const { host, paths } = await listener(t);
  const cwd = folder();
  writeFileSync(join(cwd, "local.png"), PIXEL);
  writeFileSync(join(cwd, "evil.svg"),
    `<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><rect width="40" height="40" fill="orange"/>` +
    `<image href="http://${host}/from-svg.png" width="9" height="9"/><script>window.pwned="local svg";fetch("http://${host}/svg-script")</script></svg>`);
  writeFileSync(join(cwd, "hostile.md"), own(host));
  const app = await App.start(t, ["hostile.md"], { cwd });
  await app.waitForText("Every way to reach out");
  await provoke(app);
  await app.screenshot("hostile, images blocked");
  assert.deepEqual(paths(), [], "requests while blocked");
  assert.equal(await app.run(() => window.pwned ?? null), null);

  await app.clickButton("Load images");
  await until("the pictures", () => paths().includes("/img.png") && paths().includes("/markdown.png"));
  await provoke(app);
  await app.screenshot("hostile, images loaded");
  t.diagnostic(`requested after Load images: ${[...new Set(paths())].sort().join(" ")}`);
  // Permission for pictures is not permission for anything else.
  const pictures = /^\/(markdown|reference|img|srcset-[12]x|picture|math|details|mermaid)\.png$/;
  // `//host/x.png` is asked for through https, which this listener does not speak.
  assert.deepEqual(paths().filter((path) => path !== "(not HTTP)" && !pictures.test(path)), []);
  for (const name of ["reference", "picture", "details"]) assert.ok(paths().includes(`/${name}.png`), `${name}.png was loaded`);
  assert.equal(await app.run(() => window.pwned ?? null), null);
});

test("the hostile fixtures contact nobody", async (t) => {
  const { host, paths } = await listener(t);
  const cwd = join(folder(), "hostile");
  mkdirSync(cwd);
  const names = readdirSync("fixtures/hostile").filter((name) => name.endsWith(".md"));
  for (const name of names) {
    // latin1 keeps bytes that are not UTF-8 as they are.
    const text = readFileSync(join("fixtures/hostile", name), "latin1").replaceAll("evil.example", host);
    writeFileSync(join(cwd, name), text, "latin1");
  }
  const app = await App.start(t, names, { cwd });
  assert.equal((await until("the tabs", async () => (await app.tabs()).length === names.length && app.tabs())).length, names.length);
  for (const [index, name] of names.entries()) {
    await app.run((index) => document.querySelectorAll("#strip [role=tab]")[index].click(), index);
    await until(`${name} to be active`, () =>
      app.run((index) => document.querySelectorAll("#strip [role=tab]")[index].getAttribute("aria-selected") === "true", index));
    await provoke(app);
    assert.deepEqual(paths(), [], name);
    // An alert would block this call until it is closed.
    assert.equal(await app.run(() => window.pwned ?? null), null, name);
  }
});
