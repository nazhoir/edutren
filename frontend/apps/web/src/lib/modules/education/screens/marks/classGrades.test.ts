import { expect, test } from "bun:test";
import {
	type ClassGrades,
	changesOf,
	letterOf,
	scoreOf,
	typedOf,
} from "./classGrades";

const sheet: ClassGrades = {
	title: "Tafsir A",
	scale: [
		{ min: 85, letter: "A", point: 4 },
		{ min: 75, letter: "B", point: 3 },
		{ min: 0, letter: "E", point: 0 },
	],
	students: [
		{
			krs_item_id: "a",
			full_name: "Ahmad",
			nis: null,
			numeric_score: 80.5,
			status: "DRAFT",
		},
		{
			krs_item_id: "b",
			full_name: "Budi",
			nis: null,
			numeric_score: null,
			status: null,
		},
	],
};

test("nilai dibaca dengan koma maupun titik", () => {
	expect(scoreOf("80,5")).toBe(80.5);
	expect(scoreOf("80.5")).toBe(80.5);
	expect(scoreOf(" ")).toBeNull();
	for (const wrong of ["101", "-1", "8o", "80,555"])
		expect(scoreOf(wrong)).toBeUndefined();
});

test("huruf mengikuti skala dari server", () => {
	expect(letterOf(sheet.scale, "84,99")).toBe("B");
	expect(letterOf(sheet.scale, "85")).toBe("A");
	expect(letterOf(sheet.scale, "0")).toBe("E");
	expect(letterOf(sheet.scale, "")).toBe("");
});

test("hanya nilai yang berubah yang dikirim", () => {
	const typed = typedOf(sheet);
	expect(typed).toEqual({ a: "80,5", b: "" });
	expect(changesOf(sheet, typed)).toEqual([]);
	expect(changesOf(sheet, { a: "", b: "90" })).toEqual([
		{ krs_item_id: "a", numeric_score: null },
		{ krs_item_id: "b", numeric_score: 90 },
	]);
	expect(changesOf(sheet, { a: "999", b: "" })).toEqual([]);
});
