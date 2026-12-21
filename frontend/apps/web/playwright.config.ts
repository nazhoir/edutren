import { defineConfig, devices } from "@playwright/test";

// The E2E suite targets an already running stack (not started automatically).
// E2E_BASE_URL       default http://127.0.0.1:3096
// E2E_CHROMIUM       Chromium executable path (optional, when the Playwright browser is not installed)
// E2E_IDENTIFIER     test account (email); E2E_PASSWORD the test account password. When empty, login tests are skipped.
export default defineConfig({
  testDir: "./e2e",
  testMatch: /.*\.e2e\.ts$/,
  fullyParallel: false,
  workers: 1,
  retries: 0,
  reporter: [["list"]],
  timeout: 60_000,
  use: {
    baseURL: process.env.E2E_BASE_URL ?? "http://127.0.0.1:3096",
    trace: "retain-on-failure",
    locale: "id-ID",
  },
  projects: [
    {
      name: "chromium",
      use: {
        ...devices["Desktop Chrome"],
        launchOptions: process.env.E2E_CHROMIUM
          ? { executablePath: process.env.E2E_CHROMIUM }
          : {},
      },
    },
  ],
});
