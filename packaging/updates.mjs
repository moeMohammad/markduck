#!/usr/bin/env node
// Signs the packages and writes latest.json, which installed copies read to find
// an update. docs/updates.md explains it.
//
//   packaging/updates.mjs release 1.2.0 --notes notes.md
//
// The key is in TAURI_SIGNING_PRIVATE_KEY and ..._PASSWORD. For tests and dry runs:
//   --public key.pub     the other half of that key, instead of the one in the app
//   --url http://…       where the packages will be, instead of the release page;
//                        packages may then be missing
import { execFileSync } from "node:child_process";
import { createHash, createPublicKey, verify } from "node:crypto";
import { existsSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { parseArgs } from "node:util";

const { values: options, positionals } = parseArgs({
  allowPositionals: true,
  options: {
    notes: { type: "string" },
    public: { type: "string" },
    url: { type: "string" },
  },
});
const [folder, version] = positionals;
if (!folder || !version) {
  console.error("usage: updates.mjs <folder> <x.y.z> [--notes file] [--public key.pub] [--url address]");
  process.exit(2);
}
const root = join(import.meta.dirname, "..");
const tauri = join(root, "node_modules/@tauri-apps/cli/tauri.js");
const url = options.url ?? `https://github.com/moeMohammad/markduck/releases/download/v${version}`;

// The names that src-tauri/src/updates.rs asks for.
const targets = {
  "darwin-universal": `MarkDuck_${version}_universal.app.tar.gz`,
  "windows-x86_64": `MarkDuck_${version}_x64-setup.exe`,
  "linux-x86_64-appimage": `MarkDuck_${version}_x86_64.AppImage`,
  "linux-x86_64-binary": `MarkDuck_${version}_x86_64.tar.gz`,
  "linux-x86_64-rpm": `MarkDuck_${version}_x86_64.rpm`,
  "linux-x86_64-deb": `MarkDuck_${version}_amd64.deb`,
};

const publicKey = options.public
  ? readFileSync(options.public, "utf8").trim()
  : JSON.parse(readFileSync(join(root, "src-tauri/tauri.conf.json"), "utf8")).plugins.updater.pubkey;
if (!process.env.TAURI_SIGNING_PRIVATE_KEY) {
  console.error("TAURI_SIGNING_PRIVATE_KEY is not set");
  process.exit(1);
}

/** What the app will do with it. A release signed with the wrong key could never be installed. */
function check(file, signature) {
  const lines = (text) => Buffer.from(text, "base64").toString().split("\n");
  const key = Buffer.from(lines(publicKey)[1], "base64");
  const [, packed, comment, seal] = lines(signature);
  const signed = Buffer.from(packed, "base64");
  const ed25519 = createPublicKey({
    format: "jwk",
    key: { kty: "OKP", crv: "Ed25519", x: key.subarray(10).toString("base64url") },
  });
  const trusted = comment.replace("trusted comment: ", "");
  const good =
    signed.subarray(2, 10).equals(key.subarray(2, 10)) &&
    verify(null, createHash("blake2b512").update(readFileSync(file)).digest(), ed25519, signed.subarray(10)) &&
    verify(null, Buffer.concat([signed.subarray(10), Buffer.from(trusted)]), ed25519, Buffer.from(seal, "base64")) &&
    trusted.split("\t").includes(`version:${version}`);
  if (!good) throw new Error(`${file}: the signature does not fit the public key`);
}

const platforms = {};
for (const [target, name] of Object.entries(targets)) {
  const file = join(folder, name);
  if (!existsSync(file)) {
    // Tests have only the packages of their own system.
    if (options.url) continue;
    throw new Error(`${file} is missing`);
  }
  execFileSync(process.execPath, [tauri, "signer", "sign", "--app-version", version, file], { stdio: ["ignore", "ignore", "inherit"] });
  const signature = readFileSync(`${file}.sig`, "utf8").trim();
  rmSync(`${file}.sig`); // latest.json holds it.
  check(file, signature);
  platforms[target] = { url: `${url}/${name}`, signature };
}
const notes = options.notes ? readFileSync(options.notes, "utf8").trim() : undefined;
writeFileSync(
  join(folder, "latest.json"),
  `${JSON.stringify({ version, notes, pub_date: new Date().toISOString(), platforms }, null, 2)}\n`,
);
console.log(`signed ${Object.keys(platforms).join(", ")}`);
