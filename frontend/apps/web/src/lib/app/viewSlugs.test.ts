import { describe, expect, mock, test } from "bun:test";

mock.module("$app/state", () => ({ page: {} }));
mock.module("$app/navigation", () => ({
	goto: () => {},
	invalidateAll: () => {},
}));
mock.module("$app/environment", () => ({ browser: false }));

const { MODULES } = await import("../modules/registry");
const { matchView, resolveViewKey, viewHref, viewSlug } = await import(
	"./viewSlugs"
);

describe("slug layar modul", () => {
	test("setiap layar punya slug unik di modulnya", () => {
		for (const mod of MODULES) {
			const seen = new Map<string, string>();
			for (const view of mod.views) {
				const slug = viewSlug(mod.code, view.key);
				expect(
					seen.get(slug),
					`${mod.code}: '${view.key}' dan '${seen.get(slug)}' sama-sama '${slug}'`,
				).toBeUndefined();
				seen.set(slug, view.key);
			}
		}
	});

	test("slug hanya huruf kecil, angka, dan tanda hubung", () => {
		for (const mod of MODULES)
			for (const view of mod.views) {
				expect(viewSlug(mod.code, view.key)).toMatch(
					/^[a-z0-9]+(-[a-z0-9]+)*$/,
				);
			}
	});

	test("slug Inggris dan key lama sama-sama menemukan layar", () => {
		const academic = MODULES.find((m) => m.code === "academic")!;
		expect(matchView("academic", academic.views, "academic-years")?.key).toBe(
			"tahun-ajaran",
		);
		expect(matchView("academic", academic.views, "tahun-ajaran")?.key).toBe(
			"tahun-ajaran",
		);
		expect(resolveViewKey("academic", "terms")).toBe("periode");
		expect(resolveViewKey("academic", "tidak-ada")).toBe("tidak-ada");
		expect(resolveViewKey("modul-paket", "apa-saja")).toBe("apa-saja");
	});

	test("layar yang disatukan tetap terbuka dari tautan lama", () => {
		expect(resolveViewKey("id_cards", "templates")).toBe("desainer");
		expect(resolveViewKey("id_cards", "templat")).toBe("desainer");
	});

	test("tautan memakai slug Inggris", () => {
		expect(viewHref("students", "siswa")).toBe("/modules/students/students");
		expect(viewHref("approvals", "kotak-masuk")).toBe(
			"/modules/approvals/inbox",
		);
	});
});
