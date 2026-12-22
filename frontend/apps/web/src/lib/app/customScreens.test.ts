import { describe, expect, test } from "bun:test";
import { MODULES } from "../shared/modules/registry";
import type { ViewConfig } from "../shared/modules/types";
import {
	CUSTOM_SCREENS,
	fallbackView,
	isSummaryScreen,
	SUMMARY_SCREENS,
} from "./customScreens";

const CUSTOM_VIEWS = MODULES.flatMap((module) =>
	module.views.filter((view) => view.custom).map((view) => ({ module, view })),
);

function twinOf(
	views: ViewConfig[],
	custom: ViewConfig,
): ViewConfig | undefined {
	return views.find((view) => !view.custom && view.table === custom.table);
}

describe("layar kustom yang belum dibuat", () => {
	test("daftar layar ringkasan hanya memuat layar kustom yang ada", () => {
		const keys = new Set(CUSTOM_VIEWS.map(({ view }) => view.custom));
		expect([...SUMMARY_SCREENS].filter((key) => !keys.has(key))).toEqual([]);
	});

	test("layar entri memakai form dan aturan tulis tampilan sejenis", () => {
		const candidates = CUSTOM_VIEWS.filter(({ view }) => !isSummaryScreen(view));
		expect(candidates.length).toBeGreaterThan(15);
		for (const { module, view } of candidates) {
			const twin = twinOf(module.views, view);
			const fallback = fallbackView(view, twin);
			expect(fallback.custom).toBeUndefined();
			expect(fallback.key).toBe(view.key);
			expect(fallback.label).toBe(view.label);
			expect(fallback.readonly).toBe(Boolean(twin?.readonly ?? view.readonly));
			if (twin) {
				expect(fallback.write).toBe(twin.write);
				expect(fallback.form).toBe(twin.form);
				expect(fallback.columns).toBe(twin.columns);
				expect(fallback.editBlocked).toBe(twin.editBlocked);
				expect(fallback.deleteBlocked).toBe(twin.deleteBlocked);
			}
			expect(fallback.createPath).toBe(view.createPath);
			expect(fallback.createLabel).toBe(view.createLabel);
		}
		const pending = candidates.filter(
			({ view }) => view.custom && !CUSTOM_SCREENS[view.custom],
		);
		expect(pending).toEqual([]);
	});

	test("lintas lembaga tidak membuka onboarding pegawai", () => {
		const hr = MODULES.find((module) =>
			module.views.some((view) => view.key === "lintas-lembaga"),
		);
		const view = hr?.views.find((item) => item.key === "lintas-lembaga");
		expect(view).toBeDefined();
		if (!hr || !view) return;
		const fallback = fallbackView(view, twinOf(hr.views, view));
		expect(fallback.createPath).toBeUndefined();
		expect(fallback.createLabel).not.toBe("Tambah pegawai");
	});

	test("layar ringkasan tetap hanya baca", () => {
		const summaries = CUSTOM_VIEWS.filter(({ view }) => isSummaryScreen(view));
		expect(summaries.length).toBeGreaterThan(5);
		for (const { module, view } of summaries) {
			expect(fallbackView(view, twinOf(module.views, view)).readonly).toBe(
				true,
			);
		}
	});

	test("buku nilai memakai form nilai dan kunci nilai final", () => {
		const academic = MODULES.find((module) => module.code === "academic");
		const gradebook = academic?.views.find((view) => view.key === "buku-nilai");
		expect(gradebook).toBeDefined();
		if (!academic || !gradebook) return;
		const fallback = fallbackView(gradebook, twinOf(academic.views, gradebook));
		expect(fallback.readonly).toBe(false);
		expect(fallback.label).toBe("Buku nilai");
		expect(fallback.editBlocked?.({ status: "FINAL" })).toContain("terkunci");
	});

	test("pengaturan akademik berupa ringkasan tanpa duplikasi form tahun ajaran", () => {
		const academic = MODULES.find((module) => module.code === "academic");
		const setup = academic?.views.find((view) => view.key === "pengaturan");
		expect(setup).toBeDefined();
		if (!academic || !setup) return;
		expect(SUMMARY_SCREENS.has("academic/setup")).toBe(true);
		expect(CUSTOM_SCREENS["academic/setup"]).toBeDefined();
		expect(isSummaryScreen(setup)).toBe(true);
		expect(fallbackView(setup, twinOf(academic.views, setup)).readonly).toBe(
			true,
		);
	});
});
