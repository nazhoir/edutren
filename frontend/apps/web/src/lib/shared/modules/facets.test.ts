// Daftar faset web harus sama dengan sumbernya di backend
// (`backend/crates/edutren-shared/src/facets.rs`): tabel faset menentukan menu
// mana yang menampilkan layar, sedangkan backend menentukan gerbang aksesnya.
import { describe, expect, test } from "bun:test";
import fs from "node:fs";
import path from "node:path";

import { FACET_MODULES, FACET_TABLES, facetOfTable } from "./facets";
import { MODULES } from "./registry";

function snake(variant: string): string {
	return variant.replace(/([a-z])([A-Z])/g, "$1_$2").toLowerCase();
}

function backendFacets(): Record<string, { host: string; tables: string[] }> {
	const source = fs.readFileSync(
		path.resolve(
			import.meta.dir,
			"../../../../../../../backend/crates/edutren-shared/src/facets.rs",
		),
		"utf8",
	);
	const body = source.slice(
		source.indexOf("pub const FACETS"),
		source.indexOf("\n];", source.indexOf("pub const FACETS")),
	);
	const out: Record<string, { host: string; tables: string[] }> = {};
	for (const block of body.split("Facet {").slice(1)) {
		const code = snake(/code:\s*ModuleCode::(\w+)/.exec(block)?.[1] ?? "");
		const host = snake(/host:\s*ModuleCode::(\w+)/.exec(block)?.[1] ?? "");
		const tables = [
			...block.slice(block.indexOf("tables:")).matchAll(/"([a-z_0-9]+)"/g),
		].map((match) => match[1]);
		out[code] = { host, tables };
	}
	return out;
}

describe("modul faset", () => {
	test("tabel faset web sama dengan backend", () => {
		expect(FACET_TABLES).toEqual(backendFacets());
	});

	test("setiap faset punya konfigurasi UI dan layarnya memakai data modul induk", () => {
		for (const [code, facet] of Object.entries(FACET_TABLES)) {
			const ui = FACET_MODULES.find((module) => module.code === code);
			expect(ui, code).toBeDefined();
			for (const view of ui?.views ?? []) {
				expect(view.dataModule, `${code}/${view.key}`).toBe(facet.host);
				// Tabel layar milik faset ini, atau tabel induk yang tidak dimiliki faset lain.
				expect(facetOfTable(view.table) ?? code, `${code}/${view.key}`).toBe(
					code,
				);
			}
		}
	});

	test("registri memberi layar faset modul induk sebagai pemilik data", () => {
		const tahfidz = MODULES.find((module) => module.code === "tahfidz");
		expect(tahfidz?.views.every((view) => view.module === "boarding")).toBe(
			true,
		);
	});
});
