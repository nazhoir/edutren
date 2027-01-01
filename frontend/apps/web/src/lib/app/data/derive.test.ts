import { describe, expect, test } from "bun:test";
import { MODULES } from "../../modules/index";
import { SCHEMA } from "../../shared/schema/schema";
import { bornFromNik, codeFrom, slugFrom } from "./derive";
import { initialValues, liveColumns, typedField, withChange } from "./form";

const formOf = (table: string) => {
	const view = MODULES.flatMap((module) => module.views).find(
		(one) => one.table === table,
	);
	if (!view) throw new Error(table);
	return liveColumns(SCHEMA[table]?.columns).map((column) =>
		typedField(view, column),
	);
};
const start = (table: string) => {
	const fields = formOf(table);
	return { fields, values: initialValues([{ fields }], null) };
};

describe("isian yang terisi sendiri", () => {
	test("NIK menyebut tanggal lahir dan jenis kelamin", () => {
		const today = new Date("2026-12-31T00:00:00Z");
		expect(bornFromNik("3404010708120001", today)).toEqual({
			birth_date: "2012-08-07",
			gender: "L",
		});
		expect(bornFromNik("3404014102900002", today)).toEqual({
			birth_date: "1990-02-01",
			gender: "P",
		});
		for (const wrong of ["", "340401", "3404013113120001", "3404013002120001"])
			expect(bornFromNik(wrong, today)).toBeNull();
	});

	test("kode dan alamat mengikuti nama", () => {
		expect(codeFrom("Matematika")).toBe("MAT");
		expect(codeFrom("Laboratorium Komputer 2")).toBe("LK2");
		expect(codeFrom("Fakultas Ekonomi dan Bisnis")).toBe("FEB");
		expect(codeFrom("  ")).toBe("");
		expect(slugFrom("Tentang Kami: Visi & Misi!")).toBe(
			"tentang-kami-visi-misi",
		);
	});

	test("nilai turunan mengikuti sumbernya sampai diubah sendiri", () => {
		const { fields, values } = start("edu_rooms");
		const named = withChange(fields, values, "name", "Ruang Kelas 7", true);
		expect(named.code).toBe("RK7");
		const renamed = withChange(fields, named, "name", "Ruang Kelas 8", true);
		expect(renamed.code).toBe("RK8");
		const own = withChange(fields, renamed, "code", "A-1", true);
		expect(withChange(fields, own, "name", "Aula", true).code).toBe("A-1");
		// A row that already exists keeps its code.
		expect(withChange(fields, renamed, "name", "Aula", false).code).toBe("RK8");
	});

	test("hari libur bukan hari belajar", () => {
		const { fields, values } = start("edu_calendar_events");
		const off = withChange(fields, values, "kind", "LIBUR", true);
		expect(off.is_effective_day).toBe(false);
		expect(
			withChange(fields, off, "kind", "KEGIATAN", true).is_effective_day,
		).toBe(true);
	});

	test("periode gaji dimulai dari bulan ini dan cuti berakhir di hari mulainya", () => {
		expect(String(start("mod_payroll_runs").values.period)).toMatch(
			/^\d{4}-\d{2}$/,
		);
		const { fields, values } = start("mod_leave_requests");
		expect(
			withChange(fields, values, "start_date", "2099-01-05", true).end_date,
		).toBe("2099-01-05");
	});
});
