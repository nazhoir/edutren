// K-53 P1-4: paritas izin FE ↔ BE.
// Sumber tunggal `ROLE_GRANTS` ada di `backend/crates/edutren-core/src/permissions.rs`;
// tabel FE dihasilkan oleh `tools/analysis/gen_role_grants.py`. Uji ini membaca ulang
// berkas Rust dan memastikan setiap peran kanonik FE punya izin yang sama persis.
import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import {
	type FeatureGrant,
	featureAllows,
	featureKey,
	ROLES,
	roleByCode,
} from "./permissions";

const ROOT = join(import.meta.dir, "..", "..", "..", "..", "..", "..", "..");
const RUST = join(ROOT, "backend/crates/edutren-core/src/permissions.rs");
const GENERATOR = join(ROOT, "tools/analysis/gen_role_grants.py");

const ALIAS: Record<string, string> = {
	INSTITUTION_ADMIN: "ADMIN",
	FOUNDATION_ADMIN: "ADMIN",
	BENDAHARA: "TREASURER",
	SDM: "HR",
	HEAD: "PRINCIPAL",
	KEPALA: "PRINCIPAL",
	BK: "COUNSELOR",
	GURU: "TEACHER",
	PUBLISHER: "HUMAS",
	KASIR: "CASHIER",
};

function backendGrants(): Map<string, Set<string>> {
	const src = readFileSync(RUST, "utf8");
	const start = src.indexOf("pub const ROLE_GRANTS");
	// Akhiran array ber-indentasi 2 spasi (`];` di kolom 0 juga cocok).
	const end = src.indexOf("\n];", start);
	const block = src.slice(start, end);
	const out = new Map<string, Set<string>>();
	// Baca per tuple ("NAMA", &[ Permission::..., ]) tanpa regex non-greedy.
	const tuple = /\(\s*"([A-Z_]+)",\s*&\[([^\]]*)\]/g;
	for (const m of block.matchAll(tuple)) {
		const perms = new Set<string>();
		for (const p of m[2].matchAll(/Permission::(\w+)/g)) {
			perms.add(p[1].replace(/([a-z0-9])([A-Z])/g, "$1_$2").toUpperCase());
		}
		if (!out.has(m[1])) out.set(m[1], perms);
	}
	return out;
}

describe("paritas izin FE ↔ BE (K-53 P1-4)", () => {
	test("setiap peran FE cocok dengan ROLE_GRANTS backend", () => {
		const be = backendGrants();
		const mismatches: string[] = [];
		for (const role of ROLES) {
			const canonical = ALIAS[role.code] ?? role.code;
			const expected = be.get(canonical);
			if (!expected) {
				// Peran yang belum ada di ROLE_GRANTS backend (mis. calon pendaftar).
				if (role.grants.length > 0) {
					mismatches.push(
						`${role.code}: tidak ada di ROLE_GRANTS tetapi punya izin`,
					);
				}
				continue;
			}
			const actual = new Set(role.grants);
			const missing = [...expected].filter((p) => !actual.has(p as never));
			const extra = [...actual].filter((p) => !expected.has(p));
			if (missing.length || extra.length) {
				mismatches.push(
					`${role.code}: kurang [${missing.join(", ")}], lebih [${extra.join(", ")}]`,
				);
			}
		}
		expect(mismatches).toEqual([]);
	});

	test("PAYROLL_POST ada pada peran pengelola gaji sesuai backend", () => {
		const be = backendGrants();
		for (const code of ["ADMIN", "FINANCE", "TREASURER"]) {
			expect(be.get(code)?.has("PAYROLL_POST")).toBe(true);
		}
		const feRole = (code: string) => ROLES.find((r) => r.code === code);
		expect(feRole("INSTITUTION_ADMIN")?.grants).toContain("PAYROLL_POST");
		expect(feRole("FINANCE")?.grants).toContain("PAYROLL_POST");
		expect(feRole("TREASURER")?.grants).toContain("PAYROLL_POST");
	});

	test("skrip generator tersedia untuk menyegarkan cermin FE", () => {
		const script = readFileSync(GENERATOR, "utf8");
		expect(script).toContain("ROLE_GRANTS");
		expect(script).toContain("--check");
	});
});

describe("kunci fitur dan override akses", () => {
	test("featureKey memakai modul/tabel agar cocok dengan jalur generik backend", () => {
		expect(
			featureKey({ module: "students", key: "siswa", table: "mod_students" }),
		).toBe("students/mod_students");
		expect(featureKey({ module: "students", key: "siswa" })).toBe(
			"students/siswa",
		);
	});

	test("override per layar menang; tanpa baris kembali ke izin peran", () => {
		const grants: FeatureGrant[] = [
			{
				feature_key: "students/mod_students",
				can_view: true,
				can_create: false,
				can_edit: false,
				can_delete: false,
			},
		];
		expect(featureAllows(grants, "students", "mod_students", "view")).toBe(
			true,
		);
		expect(featureAllows(grants, "students", "mod_students", "create")).toBe(
			false,
		);
		expect(featureAllows(grants, "students", "mod_students", "delete")).toBe(
			false,
		);
		expect(featureAllows(grants, "employees", "mod_employees", "view")).toBe(
			undefined,
		);
		expect(featureAllows([], "students", "mod_students", "view")).toBe(
			undefined,
		);
	});

	test("peran kustom tidak lagi ditampilkan sebagai admin bawaan", () => {
		const custom = roleByCode("AUDITOR_INTERNAL");
		expect(custom.code).toBe("AUDITOR_INTERNAL");
		expect(custom.label).toContain("AUDITOR_INTERNAL");
		expect(custom.grants).toEqual([]);
	});
});
