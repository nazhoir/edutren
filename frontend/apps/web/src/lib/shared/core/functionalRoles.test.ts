import { describe, expect, test } from "bun:test";
import {
	FUNCTIONAL_ROLES,
	functionalRoleCode,
	functionalRoleLabel,
	knownRole,
	ROLE_NAME_LIMIT,
} from "./functionalRoles";

describe("peran fungsional", () => {
	test("setiap peran punya kode unik yang muat di kolomnya", () => {
		const codes = FUNCTIONAL_ROLES.map((role) => role.value);
		expect(new Set(codes).size).toBe(codes.length);
		for (const code of codes) {
			expect(functionalRoleCode(code)).toBe(code);
			expect(code.length).toBeLessThanOrEqual(ROLE_NAME_LIMIT);
		}
	});
	test("kode tampil sebagai nama, termasuk yang ditulis tangan", () => {
		expect(functionalRoleLabel("GURU_KELAS")).toBe("Guru kelas");
		expect(functionalRoleLabel("GURU KELAS")).toBe("Guru kelas");
		expect(functionalRoleLabel("PELATIH_HADRAH")).toBe("Pelatih hadrah");
		expect(functionalRoleLabel(null)).toBe("—");
	});
	test("nama yang diketik menjadi kode", () => {
		expect(functionalRoleCode(" Pelatih hadrah & qasidah ")).toBe(
			"PELATIH_HADRAH_QASIDAH",
		);
		expect(knownRole("pustakawan")?.label).toBe("Pustakawan");
		expect(functionalRoleCode("x".repeat(60))).toHaveLength(40);
	});
});
