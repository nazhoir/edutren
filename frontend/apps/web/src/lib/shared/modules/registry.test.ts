// Registri modul tidak boleh memuat kode ganda: `/apps` merender daftar dengan
// kunci `m.code`, sehingga duplikat memicu `each_key_duplicate` (halaman 500)
// ketika katalog server kosong dan seluruh registri ditampilkan.
import { describe, expect, test } from "bun:test";

import { MODULES } from "./registry";

describe("registri modul", () => {
	test("setiap kode modul unik", () => {
		const codes = MODULES.map((module) => module.code);
		const duplicates = codes.filter(
			(code, index) => codes.indexOf(code) !== index,
		);
		expect(duplicates).toEqual([]);
	});

	test("setiap modul punya konfigurasi UI", () => {
		const withoutViews = MODULES.filter(
			(module) => module.views.length === 0,
		).map((module) => module.code);
		expect(withoutViews).toEqual([]);
	});
});
