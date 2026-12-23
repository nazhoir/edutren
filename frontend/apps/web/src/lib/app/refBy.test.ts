import { describe, expect, test } from "bun:test";
import type { ColumnDef } from "../shared/core/index";
import type { ViewConfig } from "../shared/modules/index";
import { moduleByCode } from "../shared/modules/index";
import { SCHEMA } from "../shared/schema/schema";
import { refIn, typedField, withChange } from "./form";

const fieldsOf = (module: string, key: string) => {
	const view = moduleByCode(module)?.views.find(
		(v) => v.key === key,
	) as ViewConfig;
	const columns = SCHEMA[view.table].columns as ColumnDef[];
	return columns.map((column) => typedField(view, column));
};

describe("id yang tabelnya ditentukan isian lain", () => {
	const fields = fieldsOf("attendance", "catatan");
	const person = fields.find((field) => field.name === "person_id");

	test("presensi menunjuk siswa atau pegawai menurut jenisnya", () => {
		if (!person) throw new Error("person_id tidak ada");
		expect(refIn(person, { person_type: "STUDENT" })).toBe("mod_students");
		expect(refIn(person, { person_type: "GTK" })).toBe("mod_employees");
		expect(refIn(person, {})).toBeUndefined();
	});

	test("dompet menunjuk orangnya, bukan baris siswa", () => {
		const owner = fieldsOf("wallet", "dompet").find(
			(f) => f.name === "person_id",
		);
		if (!owner) throw new Error("person_id tidak ada");
		expect(refIn(owner, { person_type: "STUDENT" })).toBe("student_persons");
	});

	test("mengganti jenis mengosongkan orang yang sudah dipilih", () => {
		const values = { person_type: "STUDENT", person_id: "a", note: "x" };
		expect(withChange(fields, values, "person_type", "GTK")).toEqual({
			person_type: "GTK",
			person_id: null,
			note: "x",
		});
		expect(withChange(fields, values, "person_type", "STUDENT").person_id).toBe(
			"a",
		);
		expect(withChange(fields, values, "note", "y").person_id).toBe("a");
	});
});
