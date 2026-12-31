// Writes THIRD-PARTY-NOTICES.txt: the licences of everything that ends up in
// the packages. Run after changing a dependency: node packaging/notices.mjs
//   --check   only says whether the file is up to date
import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";

const root = join(import.meta.dirname, "..");
const target = join(root, "THIRD-PARTY-NOTICES.txt");
const run = (command, ...args) =>
  execFileSync(command, args, { cwd: root, maxBuffer: 1 << 28, encoding: "utf8" });

const licenceFiles = (folder) =>
  readdirSync(folder, { withFileTypes: true })
    .filter((f) => f.isFile() && /^(licen[cs]e|copying|copyright|notice|unlicense)/i.test(f.name))
    .map((f) => f.name)
    .sort()
    .map((name) => readFileSync(join(folder, name), "utf8").replace(/\r\n/g, "\n").trim());

const packages = [];

// Crates that are linked into the app, on any platform; not build or test tools.
const cargo = JSON.parse(run("cargo", "metadata", "--format-version", "1", "--locked"));
const nodes = new Map(cargo.resolve.nodes.map((node) => [node.id, node]));
const byId = new Map(cargo.packages.map((p) => [p.id, p]));
const seen = new Set();
const queue = cargo.packages.filter((p) => p.name === "markduck").map((p) => p.id);
while (queue.length) {
  const id = queue.pop();
  if (seen.has(id)) continue;
  seen.add(id);
  for (const dep of nodes.get(id).deps) {
    if (dep.dep_kinds.some((kind) => kind.kind === null)) queue.push(dep.pkg);
  }
}
for (const id of seen) {
  const p = byId.get(id);
  if (!p.source) continue;
  packages.push({
    name: `${p.name} ${p.version}`,
    licence: p.license ?? "see below",
    link: p.repository ?? `https://crates.io/crates/${p.name}`,
    texts: licenceFiles(dirname(p.manifest_path)),
  });
}

// npm packages that the UI is built from.
for (const line of run("npm", "ls", "--omit=dev", "--all", "--parseable").trim().split("\n")) {
  if (!line.includes("node_modules") || !existsSync(join(line, "package.json"))) continue;
  const p = JSON.parse(readFileSync(join(line, "package.json"), "utf8"));
  if (p.name.startsWith("@types/")) continue;
  packages.push({
    name: `${p.name} ${p.version}`,
    licence: p.license ?? "see below",
    link: (p.repository?.url ?? p.repository ?? `https://www.npmjs.com/package/${p.name}`)
      .toString().replace(/^git\+/, "").replace(/\.git$/, ""),
    texts: licenceFiles(line),
  });
}

const order = (a, b) => (a < b ? -1 : a > b ? 1 : 0);
packages.sort((a, b) => order(a.name, b.name));

const texts = new Map();
for (const p of packages) {
  for (const text of p.texts) {
    const key = text.replace(/\s+/g, " ");
    if (!texts.has(key)) texts.set(key, { text, users: [] });
    texts.get(key).users.push(p.name);
  }
}

const rule = "=".repeat(78);
const out = [
  "MarkDuck contains the following third-party software.",
  "",
  ...packages.map((p) => `- ${p.name} (${p.licence}) ${p.link}`),
];
for (const { text, users } of texts.values()) {
  out.push("", rule, ...[...new Set(users)].map((user) => user), rule, "", text);
}
// Not packages of their own: the syntax definitions inside two-face.
out.push(
  "", rule, "Syntax definitions for highlighting", rule, "",
  run("cargo", "run", "-q", "--locked", "-p", "markduck-core", "--example", "syntax_licences").trim(),
);
const content = out.join("\n") + "\n";

if (process.argv.includes("--check")) {
  if (!existsSync(target) || readFileSync(target, "utf8") !== content) {
    console.error("THIRD-PARTY-NOTICES.txt is out of date: run node packaging/notices.mjs");
    process.exit(1);
  }
} else {
  writeFileSync(target, content);
  console.log(`${packages.length} packages, ${texts.size} texts, ${Math.round(content.length / 1024)} KB`);
  const bare = packages.filter((p) => !p.texts.length).map((p) => p.name);
  if (bare.length) console.log(`without a licence file, listed only: ${bare.join(", ")}`);
}
