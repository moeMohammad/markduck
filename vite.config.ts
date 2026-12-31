import { readFileSync } from "node:fs";
import type { Plugin } from "vite";
import { defineConfig } from "vitest/config";

/** The policy the real app runs under, so that the tests fail on anything it would block. */
function contentSecurityPolicy(): string {
  let { csp } = JSON.parse(readFileSync("src-tauri/tauri.conf.json", "utf8")).app.security;
  // Until the app sets a real policy.
  if (!csp || csp === "default-src 'none'") csp = "default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; font-src 'self'; img-src 'self' data: mdimg: http://mdimg.localhost; connect-src ipc: http://ipc.localhost";
  if (typeof csp === "string") return csp;
  return Object.entries(csp as Record<string, string | string[]>)
    .map(([name, value]) => `${name} ${Array.isArray(value) ? value.join(" ") : value}`)
    .join("; ");
}

/** Every webview reads woff2. The woff and ttf copies would triple the size of the math fonts. */
const woff2Only: Plugin = {
  name: "katex-woff2-only",
  enforce: "pre",
  transform(code, id) {
    if (!/katex.*\.css/.test(id)) return;
    return { code: code.replace(/,url\([^)]*\.(?:woff|ttf)\) format\("(?:woff|truetype)"\)/g, ""), map: null };
  },
};

export default defineConfig(({ command, isPreview }) => ({
  root: "ui",
  clearScreen: false,
  plugins: [woff2Only],
  server: { port: 1420, strictPort: true },
  preview: {
    port: 4173,
    strictPort: true,
    headers: command === "serve" && isPreview ? { "Content-Security-Policy": contentSecurityPolicy() } : {},
  },
  test: { root: ".", include: ["ui/unit/**/*.test.ts"], css: true },
  build: {
    outDir: "../dist",
    emptyOutDir: true,
    target: ["es2022", "safari16"],
    // A small font inlined as data: would need `font-src data:` in the security policy.
    assetsInlineLimit: 0,
    chunkSizeWarningLimit: 4000,
  },
}));
