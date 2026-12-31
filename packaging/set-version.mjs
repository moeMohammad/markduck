#!/usr/bin/env node
// The version lives in Cargo.toml. Tauri reads it from there, because
// tauri.conf.json names none; the copies that cannot refer to it are kept in step
// by this script.
//
//   packaging/set-version.mjs 1.2.0      write it everywhere
//   packaging/set-version.mjs --check    fail if any copy disagrees
//   packaging/set-version.mjs --print    print it
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
const metainfo = "src-tauri/linux/io.github.moemohammad.markduck.metainfo.xml";

// Each pattern captures what is before and after the version, so that writing
// touches nothing else in the file.
const places = [
  ["Cargo.toml", /(\[workspace\.package\]\s+version = ")([^"]+)(")/],
  ["Cargo.lock", /(\[\[package\]\]\nname = "markduck"\nversion = ")([^"]+)(")/],
  ["Cargo.lock", /(\[\[package\]\]\nname = "markduck-core"\nversion = ")([^"]+)(")/],
  ["package.json", /(^\{[^{]*?"version": ")([^"]+)(")/],
  ["package-lock.json", /(^\{[^{]*?"version": ")([^"]+)(")/],
  ["package-lock.json", /("packages": \{\s+"": \{[^{]*?"version": ")([^"]+)(")/],
  // The newest release comes first.
  [metainfo, /(<releases>\s*<release version=")([^"]+)(")/],
];

const read = (file) => readFileSync(root + file, "utf8");
function find(file, pattern) {
  const match = read(file).match(pattern);
  if (!match) throw new Error(`${file}: no version where one was expected`);
  return match[2];
}

const arg = process.argv[2];
const current = find(...places[0]);

if (arg === "--print") {
  console.log(current);
} else if (arg === "--check") {
  const wrong = places.filter((place) => find(...place) !== current);
  for (const place of wrong) console.error(`${place[0]} says ${find(...place)}, Cargo.toml ${current}`);
  if ("version" in JSON.parse(read("src-tauri/tauri.conf.json"))) {
    console.error("src-tauri/tauri.conf.json must not name a version, it comes from Cargo.toml");
    process.exit(1);
  }
  if (wrong.length) process.exit(1);
  console.log(`version ${current} everywhere`);
} else if (/^\d+\.\d+\.\d+(-[0-9A-Za-z.]+)?$/.test(arg ?? "")) {
  if (arg !== current) {
    const today = new Date().toISOString().slice(0, 10);
    writeFileSync(
      root + metainfo,
      read(metainfo).replace(/(<releases>\n)/, `$1    <release version="${arg}" date="${today}"/>\n`),
    );
  }
  for (const [file, pattern] of places) {
    find(file, pattern);
    writeFileSync(root + file, read(file).replace(pattern, `$1${arg}$3`));
  }
  console.log(`${current} -> ${arg}. Now move the Unreleased notes in CHANGELOG.md under it.`);
} else {
  console.error("usage: set-version.mjs <x.y.z> | --check | --print");
  process.exit(2);
}
