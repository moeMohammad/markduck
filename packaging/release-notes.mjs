#!/usr/bin/env node
// Prints the CHANGELOG.md section of one version, for the body of its release.
//
//   packaging/release-notes.mjs 1.2.0
//   packaging/release-notes.mjs 1.2.0 --or-unreleased   for dry runs before the notes are moved
import { readFileSync } from "node:fs";

const [version, fallback] = process.argv.slice(2);
if (!version) {
  console.error("usage: release-notes.mjs <x.y.z> [--or-unreleased]");
  process.exit(2);
}
const changelog = readFileSync(new URL("../CHANGELOG.md", import.meta.url), "utf8");

function section(name) {
  const lines = changelog.split("\n");
  const start = lines.findIndex((line) => line.startsWith(`## [${name}]`));
  if (start < 0) return "";
  const rest = lines.slice(start + 1);
  // The next version, or the link definitions that end the file.
  const end = rest.findIndex((line) => /^## |^\[[^\]]+\]: /.test(line));
  return rest.slice(0, end < 0 ? undefined : end).join("\n").trim();
}

const notes = section(version) || (fallback === "--or-unreleased" ? section("Unreleased") : "");
if (!notes) {
  console.error(`CHANGELOG.md has no notes for ${version}`);
  process.exit(1);
}
console.log(notes);
