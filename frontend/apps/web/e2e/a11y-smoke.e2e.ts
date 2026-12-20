import AxeBuilder from "@axe-core/playwright";
import { expect, test } from "@playwright/test";

// Uji ujung-ke-ujung awal (F5.02): halaman publik dan alur masuk, dengan pemindaian axe.
// Hanya pembacaan; tidak mengubah data di basis data.

const WCAG_TAGS = ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"];

function blocking<T extends { impact?: string | null }>(violations: T[]): T[] {
  return violations.filter((v) => v.impact === "critical" || v.impact === "serious");
}

test("halaman masuk tidak punya pelanggaran WCAG kritis/serius", async ({ page }) => {
  await page.goto("/login");
  await expect(page.getByRole("heading", { name: "Masuk", exact: true })).toBeVisible();
  await expect(page.locator("html")).toHaveAttribute("lang", "id");

  const result = await new AxeBuilder({ page }).withTags(WCAG_TAGS).analyze();
  expect(blocking(result.violations).map((v) => v.id)).toEqual([]);
});

test("kolom masuk punya label yang dapat diakses", async ({ page }) => {
  await page.goto("/login");
  await expect(page.getByLabel("E-mail atau Nomor HP")).toBeVisible();
  await expect(page.getByLabel("Kata sandi", { exact: true })).toBeVisible();
});

test("masuk dengan akun uji lalu keluar dari halaman login", async ({ page }) => {
  const identifier = process.env.E2E_IDENTIFIER;
  const password = process.env.E2E_PASSWORD;
  test.skip(!identifier || !password, "E2E_IDENTIFIER / E2E_PASSWORD belum diisi");

  await page.goto("/login");
  await page.getByLabel("E-mail atau Nomor HP").fill(identifier!);
  await page.getByLabel("Kata sandi", { exact: true }).fill(password!);
  await page.getByRole("button", { name: "Masuk", exact: true }).click();

  // Akun multi-konteks (K-58) melihat pemilih ruang kerja; pilih yang pertama.
  const picker = page.getByRole("heading", { name: "Pilih ruang kerja", exact: true });
  const pickerOrLeft = await Promise.race([
    picker.waitFor({ state: "visible", timeout: 20_000 }).then(() => "picker" as const),
    page.waitForURL((url) => !url.pathname.startsWith("/login"), { timeout: 20_000 }).then(() => "left" as const),
  ]);
  if (pickerOrLeft === "picker") {
    await page.locator("section ul li button").first().click();
  }

  await page.waitForURL((url) => !url.pathname.startsWith("/login"), { timeout: 20_000 });

  const result = await new AxeBuilder({ page }).withTags(WCAG_TAGS).analyze();
  expect(blocking(result.violations).map((v) => v.id)).toEqual([]);
});
