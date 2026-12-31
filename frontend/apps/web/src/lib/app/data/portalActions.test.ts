import { expect, test } from "bun:test";
import { ACTIONS } from "../actions";

test("portal hanya membuka aksi perkuliahan dosen", () => {
	const open = Object.values(ACTIONS)
		.flat()
		.filter((action) => action.portal)
		.map(({ table, key }) => `${table}.${key}`);
	expect(open.sort()).toEqual([
		"pt_class_offerings.grades",
		"pt_grades.revise",
		"pt_krs_entries.classes",
		"pt_krs_entries.status",
	]);
});
