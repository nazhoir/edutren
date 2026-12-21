// Tests terminology per institution type: terms change without changing module code,
// and institution overrides win over the institution type preset.
import { describe, expect, test } from "bun:test";

import { getTerminology, type InstitutionCategory } from "@edutren/i18n-terms";

describe("terminologi per jenis lembaga", () => {
	test.each<[InstitutionCategory, string]>([
		["FORMAL", "Siswa"],
		["PESANTREN", "Santri"],
		["DINIYAH", "Santri"],
		["NON_FORMAL", "Peserta"],
		["HIGHER_ED", "Mahasiswa"],
	])("%s menyebut peserta didik sebagai %s", (category, expected) => {
		expect(getTerminology(category).student).toBe(expected);
	});

	test("jenis lembaga tidak dikenal jatuh ke preset FORMAL", () => {
		expect(getTerminology(undefined).student).toBe("Siswa");
		expect(getTerminology("TIDAK_ADA").student).toBe("Siswa");
	});

	test("penimpaan lembaga menang atas preset, sisanya tetap dari preset", () => {
		const terms = getTerminology("PESANTREN", {
			student: "Santri Mukim",
			group: "Halaqah Tahfizh",
		});
		expect(terms.student).toBe("Santri Mukim");
		expect(terms.group).toBe("Halaqah Tahfizh");
		expect(terms.headmaster).toBe("Mudir / Pimpinan Pondok");
	});

	test("seluruh kunci istilah selalu terisi", () => {
		const keys = [
			"student",
			"teacher",
			"group",
			"level",
			"period",
			"headmaster",
			"idNumber",
		] as const;
		const empty = keys.filter((key) => !getTerminology("HIGHER_ED")[key]);
		expect(empty).toEqual([]);
	});
});
