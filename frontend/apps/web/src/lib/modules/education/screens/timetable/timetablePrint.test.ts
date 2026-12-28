import { describe, expect, test } from "bun:test";
import { defaultProfile } from "../../../../print/profile";
import { type Board, defaultPlan, type Entry, slotsFromPlan } from "./timetable";
import {
	classTables,
	codeList,
	codeText,
	outsideText,
	schoolTable,
	timetableLayout,
	weekPages,
	withTeachingDays,
} from "./timetablePrint";

const slots = slotsFromPlan(defaultPlan(), "REGULER");
const lessons = slots.filter((s) => s.kind === "PELAJARAN");
const entry = (over: Partial<Entry>): Entry => ({
	id: "e1",
	period_id: "p",
	group_id: "a",
	group_name: "X A",
	assignment_id: null,
	subject: "Matematika",
	employee_id: "t1",
	teacher: "Bu Ani",
	group_label: null,
	day_of_week: 1,
	starts_minute: lessons[0].starts_minute,
	ends_minute: lessons[0].ends_minute,
	room: null,
	room_shared: false,
	schedule_mode: "EVERY_WEEK",
	cycle_length: 1,
	active_weeks: [],
	cycle_anchor_date: null,
	specific_dates: [],
	week_label: null,
	...over,
});
const groups = [
	{ id: "a", name: "X A", grade: "X" },
	{ id: "b", name: "X B", grade: "X" },
];
const board: Board = {
	period_id: "p",
	periods: [],
	school_days: [1, 2],
	slots,
	groups,
	subjects: [
		{ id: "s1", code: "MTK", name: "Matematika", weekly_hours: 4 },
		{ id: "s2", code: "FIS", name: "Fisika", weekly_hours: 2 },
	],
	teachers: [
		{ id: "t1", name: "Bu Ani" },
		{ id: "t2", name: "Pak Budi" },
		{ id: "t3", name: "Bu Cici" },
	],
	teacher_days: {},
	teacher_codes: { t1: "12", t2: "3" },
	rooms: [],
	assignments: [],
	entries: [
		entry({}),
		entry({
			id: "e2",
			group_id: "b",
			group_name: "X B",
			subject: "fisika",
			employee_id: "t2",
			teacher: "Pak Budi",
		}),
	],
	can_manage: true,
};

describe("cetak jadwal", () => {
	test("satu lembaga: satu kolom per kelas, jeda membentang", () => {
		const days = schoolTable(board, groups);
		expect(days.map((d) => d.name)).toEqual(["Senin", "Selasa"]);
		const [first, , , , rest] = days[0].rows;
		expect(first).toMatchObject({ kind: "lesson", number: 1 });
		expect(
			first.kind === "lesson" && first.cells.map((c) => c.map((e) => e.id)),
		).toEqual([["e1"], ["e2"]]);
		expect(rest).toMatchObject({ kind: "break", label: "Istirahat" });
	});

	test("hari tanpa pelajaran tidak dicetak", () => {
		const week = { ...board, school_days: [1, 2, 3, 6] };
		const taught = [...new Set(board.entries.map((e) => e.day_of_week))].sort();
		expect(withTeachingDays(week).school_days).toEqual(taught);
		expect(withTeachingDays({ ...week, entries: [] }).school_days).toEqual([1, 2, 3, 6]);
	});

	test("kode mapel dan guru, tanpa kode memakai nama", () => {
		expect(codeText(board, board.entries[0])).toBe("MTK / 12");
		expect(codeText(board, board.entries[1])).toBe("FIS / 3");
		expect(
			codeText(
				board,
				entry({ subject: "Pramuka", employee_id: null, teacher: null }),
			),
		).toBe("Pramuka");
		expect(codeText(board, entry({ employee_id: "t3", teacher: "Bu Cici" }))).toBe(
			"MTK / Bu Cici",
		);
	});

	test("daftar kode hanya yang dipakai, urut angka", () => {
		expect(codeList(board, board.entries)).toEqual({
			subjects: [
				{ code: "FIS", name: "Fisika" },
				{ code: "MTK", name: "Matematika" },
			],
			teachers: [
				{ code: "3", name: "Pak Budi" },
				{ code: "12", name: "Bu Ani" },
			],
		});
	});

	test("kelas yang tidak muat pindah ke tabel berikutnya secara merata", () => {
		const layout = timetableLayout(defaultProfile("SMA Uji"));
		expect(layout.widthMm).toBe(297);
		const many = Array.from({ length: 24 }, (_, i) => ({
			id: `${i}`,
			name: `K${i}`,
			grade: "X",
		}));
		expect(classTables(many, "codes", layout).map((t) => t.length)).toEqual([
			12, 12,
		]);
		expect(classTables(many, "names", layout).map((t) => t.length)).toEqual([
			8, 8, 8,
		]);
		expect(classTables(many.slice(0, 18), "codes", layout)).toHaveLength(1);
		expect(classTables([], "codes", layout)).toEqual([]);
	});

	test("per guru melewati yang belum punya jadwal", () => {
		expect(weekPages(board, "teacher").map((p) => p.title)).toEqual([
			"Bu Ani",
			"Pak Budi",
		]);
		expect(weekPages(board, "class", "b").map((p) => p.title)).toEqual(["X B"]);
	});

	test("pelajaran di luar jam ditulis lengkap", () => {
		const late = entry({ starts_minute: 1000, ends_minute: 1060 });
		expect(outsideText(board, [late])).toEqual([
			"X A, Senin 16.40–17.40: Matematika (Bu Ani)",
		]);
	});
});
