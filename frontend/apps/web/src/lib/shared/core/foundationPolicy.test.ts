import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import {
	DECISIONS,
	MODULE_ACCESS,
	mayWrite,
	moduleAccess,
} from "./foundationPolicy";

const RUST = readFileSync(
	join(
		import.meta.dir,
		"../../../../../../..",
		"backend/crates/edutren-core/src/foundation_policy.rs",
	),
	"utf8",
);

function block(name: string): string {
	const start = RUST.indexOf(`pub const ${name}`);
	return RUST.slice(start, RUST.indexOf("\n];", start));
}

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
		const decisions = [
			...block("DECISIONS").matchAll(/\("([A-Z]+)", "([^"]+)"\)/g),
		].map((m) => [m[1], m[2]]);
		expect(DECISIONS.map((d) => [...d])).toEqual(decisions);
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
