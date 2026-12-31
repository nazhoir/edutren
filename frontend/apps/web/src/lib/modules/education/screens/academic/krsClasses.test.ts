import { expect, test } from "bun:test";
import { roomText } from "../../../../shared/core/meetings";
import {
	type ClassOption,
	changeText,
	creditsOf,
	found,
	scheduleText,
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
	meetings: [],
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

const at = (id: string, day: number, from: number, to: number) =>
	option(id, {
		meetings: [{ day_of_week: day, starts_minute: from, ends_minute: to }],
	});

test("kelas pada jam yang sama dan prasyarat yang belum lulus tidak bisa dipilih", () => {
	const list = [
		at("1", 1, 480, 580),
		at("2", 1, 540, 600),
		at("3", 1, 580, 680),
		at("4", 2, 480, 580),
		option("5"),
	];
	const why = list.map((one) => whyNot(one, list, new Set(["1"]), 24));
	expect(why).toEqual([null, "Jamnya bentrok dengan Tafsir", null, null, null]);
	const locked = option("6", { missing_prerequisite: "Ulumul Quran" });
	expect(whyNot(locked, [locked], new Set(), 24)).toBe(
		"Prasyarat Ulumul Quran belum lulus",
	);
	// Picked before the rule: it can still be taken off.
	expect(whyNot(locked, [locked], new Set(["6"]), 24)).toBeNull();
});

test("pertemuan kedua ikut diperiksa bentroknya", () => {
	const twice = option("1", {
		meetings: [
			{ day_of_week: 3, starts_minute: 480, ends_minute: 580 },
			{ day_of_week: 5, starts_minute: 480, ends_minute: 580 },
		],
	});
	const list = [twice, at("2", 5, 500, 520), at("3", 4, 500, 520)];
	expect(whyNot(list[1], list, new Set(["1"]), 24)).toBe(
		"Jamnya bentrok dengan Tafsir",
	);
	expect(whyNot(list[2], list, new Set(["1"]), 24)).toBeNull();
});

test("tulisan jadwal", () => {
	expect(scheduleText(at("1", 7, 480, 580))).toBe("Minggu 08.00–09.40");
	expect(scheduleText(option("1", { schedule_label: "Kuliah blok" }))).toBe(
		"Kuliah blok",
	);
	expect(scheduleText(option("1"))).toBe("Jadwal belum diisi");
	const week = (rooms: [string, string]) =>
		option("1", {
			meetings: rooms.map((room, index) => ({
				day_of_week: index + 1,
				starts_minute: 480,
				ends_minute: 580,
				room,
			})),
		});
	expect(scheduleText(week(["101", "101"]))).toBe(
		"Senin 08.00–09.40 dan Selasa 08.00–09.40 · Ruang 101",
	);
	expect(scheduleText(week(["101", "Lab"]))).toBe(
		"Senin 08.00–09.40, Ruang 101; Selasa 08.00–09.40, Lab",
	);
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

test("ruang tidak ditulis dua kali", () => {
	expect(roomText("101")).toBe("Ruang 101");
	expect(roomText("Ruang 101")).toBe("Ruang 101");
	expect(roomText("Lab Komputer")).toBe("Lab Komputer");
	expect(roomText(null)).toBe("");
});
