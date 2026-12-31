import { defineConfig, devices } from "@playwright/test";

// WebKit is the engine behind Safari. It is not installed everywhere, so CI asks for it.
const webkit = process.env.APEX_WEBKIT
  ? [
      { name: "iphone-webkit", use: { ...devices["iPhone 15 landscape"] } },
      { name: "ipad-webkit", use: { ...devices["iPad (gen 7)"] } },
    ]
  : [];

export default defineConfig({
  testDir: "tests",
  fullyParallel: true,
  use: { baseURL: "http://localhost:4173", trace: "off" },
  projects: [
    { name: "desktop", use: { ...devices["Desktop Chrome"] } },
    { name: "iphone", use: { ...devices["iPhone 15 landscape"], browserName: "chromium" } },
    ...webkit,
  ],
  webServer: {
    command: "npx vite preview --port 4173 --strictPort",
    port: 4173,
    reuseExistingServer: false,
  },
});
