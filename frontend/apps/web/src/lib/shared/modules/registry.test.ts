// The module registry must not hold duplicate codes: `/apps` renders the list with
// the key `m.code`, so duplicates trigger `each_key_duplicate` (a 500 page)
// when the server catalog is empty and the whole registry is shown.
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
