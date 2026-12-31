import { defineConfig, devices } from "@playwright/test";

/** `UI_CHANNEL=chrome` uses an installed Chrome instead of the browser Playwright downloads. */
const channel = process.env.UI_CHANNEL;
const port = 4173;

export default defineConfig({
  testDir: "ui/tests",
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  retries: process.env.CI ? 1 : 0,
  reporter: process.env.CI ? [["list"], ["html", { open: "never" }]] : "line",
  timeout: 20_000,
  use: {
    baseURL: `http://localhost:${port}`,
    // The default size of the app's window.
    viewport: { width: 960, height: 1000 },
    trace: "retain-on-failure",
  },
  projects: [
    { name: "chromium", use: { ...devices["Desktop Chrome"], viewport: { width: 960, height: 1000 }, channel } },
    // The closest thing to WKWebView and WebKitGTK.
    { name: "webkit", use: { ...devices["Desktop Safari"], viewport: { width: 960, height: 1000 } } },
  ],
  webServer: {
    // The built app under its real security policy, not the development server.
    command: "npx vite build --logLevel warn && npx vite preview",
    url: `http://localhost:${port}`,
    reuseExistingServer: !process.env.CI,
  },
});
