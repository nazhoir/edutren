import { defineConfig, devices } from "@playwright/test";

// Suite E2E menargetkan stack yang sudah berjalan (tidak dijalankan otomatis).
// E2E_BASE_URL       default http://127.0.0.1:3096
// E2E_CHROMIUM       jalur executable Chromium (opsional, bila browser Playwright belum dipasang)
// E2E_IDENTIFIER     akun uji (e-mail); E2E_PASSWORD sandi akun uji. Bila kosong, uji login dilewati.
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
