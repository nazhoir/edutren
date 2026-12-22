import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import {
	DECISIONS,
	FOUNDATION_BASIC_TABLES,
	FOUNDATION_DATA,
	MODULE_ACCESS,
	mayWrite,
	mayWriteTable,
	moduleAccess,
} from "./foundationPolicy";

const source = (file: string) =>
	readFileSync(
		join(
			import.meta.dir,
			"../../../../../../..",
			"backend/crates/edutren-core/src",
			file,
		),
		"utf8",
	);
const RUST = source("foundation_policy.rs");

function block(name: string, rust = RUST): string {
	const start = rust.indexOf(`pub const ${name}`);
	return rust.slice(start, rust.indexOf("\n];", start));
}

const routes = (name: string) =>
	[...block(name).matchAll(/\("([A-Z]+)", "([^"]+)"\)/g)].map((m) => [
		m[1],
		m[2],
	]);

const foundation = { role_code: "FOUNDATION_ADMIN", scope_type: "FOUNDATION" };
const institution = {
	role_code: "FOUNDATION_ADMIN",
	scope_type: "INSTITUTION",
};

describe("aturan admin yayasan", () => {
	test("sama dengan backend", () => {
		const access = Object.fromEntries(
			[
				...block("MODULE_ACCESS").matchAll(
					/\("(\w+)", FoundationAccess::(\w+)\)/g,
				),
			].map((m) => [m[1], m[2].toLowerCase()]),
		);
		expect(MODULE_ACCESS).toEqual(access as typeof MODULE_ACCESS);
		expect(DECISIONS.map((d) => [...d])).toEqual(routes("DECISIONS"));
		expect(FOUNDATION_DATA.map((d) => [...d])).toEqual(
			routes("FOUNDATION_DATA"),
		);
		const tables = block(
			"FOUNDATION_BASIC_TABLES",
			source("foundation_basic.rs"),
		).matchAll(/\("academic", "(\w+)"\)/g);
		expect([...FOUNDATION_BASIC_TABLES]).toEqual([...tables].map((m) => m[1]));
	});

	test("data lembaga hanya dilihat, keputusan tetap boleh", () => {
		expect(moduleAccess(foundation, "students")).toBe("view");
		expect(mayWrite(foundation, "students", "POST", "/students")).toBe(false);
		expect(
			mayWrite(institution, "payroll", "post", "/api/v1/payroll/runs/{id}/post"),
		).toBe(true);
		expect(
			mayWrite(institution, "payroll", "post", "/payroll/runs/{id}/calculate"),
		).toBe(false);
	});

	test("data dasar akademik diisi di ruang kerja yayasan", () => {
		for (const [role, open] of [
			[foundation, true],
			[institution, false],
		] as const) {
			expect(mayWriteTable(role, "academic", "edu_subjects")).toBe(open);
			expect(
				mayWrite(role, "academic", "post", "/academic/years/{id}/activate"),
			).toBe(open);
			expect(mayWriteTable(role, "academic", "edu_study_groups")).toBe(false);
		}
	});

	test("modul milik yayasan penuh hanya di ruang kerja yayasan", () => {
		expect(moduleAccess(foundation, "employees")).toBe("full");
		expect(moduleAccess(institution, "employees")).toBe("view");
		expect(moduleAccess(institution, "counseling")).toBe("closed");
	});

	test("peran lain tidak dibatasi", () => {
		const admin = { role_code: "INSTITUTION_ADMIN", scope_type: "INSTITUTION" };
		expect(moduleAccess(admin, "counseling")).toBe("full");
		expect(mayWrite(admin, "students", "POST", "/students")).toBe(true);
	});
});
