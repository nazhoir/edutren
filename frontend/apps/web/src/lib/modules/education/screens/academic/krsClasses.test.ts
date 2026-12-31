import { expect, test } from "bun:test";
import {
	type ClassOption,
	changeText,
	creditsOf,
	found,
	whyNot,
} from "./krsClasses";

const option = (id: string, extra: Partial<ClassOption> = {}): ClassOption => ({
	id,
	class_code: "A",
	course_id: `mk-${id}`,
	course_code: `MK${id}`,
	course_name: "Tafsir",
	credits: 3,
	semester_no: 1,
	lecturer_name: "Bu Sari",
	schedule_label: null,
	room: null,
	capacity: 40,
	taken: 0,
	chosen: false,
	missing_prerequisite: null,
	...extra,
});

test("satu mata kuliah hanya dari satu kelas", () => {
	const list = [
		option("1", { course_id: "x" }),
		option("2", { course_id: "x", class_code: "B" }),
	];
	expect(whyNot(list[1], list, new Set(["1"]), 24)).toBe(
		"Sudah dipilih di kelas A",
	);
	expect(whyNot(list[1], list, new Set(), 24)).toBeNull();
});

test("kelas penuh dan batas SKS menahan pilihan baru, bukan yang sudah dipegang", () => {
	const full = option("1", { capacity: 1, taken: 1 });
	const mine = { ...full, chosen: true };
	expect(whyNot(full, [full], new Set(), 24)).toBe("Kelas penuh");
	expect(whyNot(mine, [mine], new Set(), 24)).toBeNull();
	const list = [option("1"), option("2")];
	expect(whyNot(list[1], list, new Set(["1"]), 5)).toBe("Melebihi batas 5 SKS");
	expect(whyNot(list[0], list, new Set(["1"]), 2)).toBeNull();
});

test("ringkasan perubahan dan total SKS", () => {
	const list = [option("1", { chosen: true }), option("2"), option("3")];
	expect(changeText(list, new Set(["1"]))).toBe("");
	expect(changeText(list, new Set(["2", "3"]))).toBe(
		"2 kelas ditambah, 1 kelas dilepas",
	);
	expect(creditsOf(list, new Set(["2", "3"]))).toBe(6);
});

test("pencarian mencakup dosen dan kode", () => {
	const list = [option("1"), option("2", { lecturer_name: "Pak Umar" })];
	expect(found(list, "umar").map((o) => o.id)).toEqual(["2"]);
	expect(found(list, "mk1").map((o) => o.id)).toEqual(["1"]);
	expect(found(list, " ")).toHaveLength(2);
});
