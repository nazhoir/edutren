import { describe, expect, test } from "bun:test";
import {
	type Assignment,
	type Board,
	blockedReason,
	defaultPlan,
	draftProblem,
	type Entry,
	gridRows,
	hoursLeft,
	lessonCount,
	lessonOf,
	lessonsOf,
	lessonDates,
	substituteBusy,
	outsideGrid,
	planFromSlots,
	planProblem,
	roomTaken,
	type Slot,
	slotsFromPlan,
	swapBlocked,
	weeksMeet,
	weeksOf,
	withLessonCount,
	withLessonMinutes,
} from "./timetable";

const slots = slotsFromPlan(defaultPlan(), "REGULER");
const friday = slotsFromPlan(
	withLessonCount(withLessonMinutes(defaultPlan(), 30), 5),
	"JUMAT",
);
const slot = (n: number) =>
	slots.filter((s) => s.kind === "PELAJARAN")[n - 1] as Slot;

const math: Assignment = {
	id: "a1",
	group_id: "x",
	subject_id: "s1",
	subject: "Matematika",
	employee_id: "t1",
	teacher: "Bu Ani",
	weekly_hours: 4,
	group_label: null,
	has_members: false,
	member_count: 0,
};
const entry = (over: Partial<Entry>): Entry => ({
	id: "e1",
	period_id: "p",
	group_id: "x",
	group_name: "X A",
	assignment_id: "a1",
	subject: "Matematika",
	employee_id: "t1",
	teacher: "Bu Ani",
	group_label: null,
	day_of_week: 1,
	starts_minute: slot(1).starts_minute,
	ends_minute: slot(1).ends_minute,
	room: null,
	room_shared: false,
	schedule_mode: "EVERY_WEEK",
	cycle_length: 1,
	active_weeks: [1],
	cycle_anchor_date: null,
	specific_dates: [],
	week_label: null,
	...over,
});
const board = (over: Partial<Board> = {}): Board => ({
	period_id: "p",
	periods: [],
	school_days: [1, 2, 5],
	slots: [...slots, ...friday],
	groups: [],
	subjects: [],
	teachers: [],
	teacher_codes: {},
	teacher_days: {},
	rooms: [],
	assignments: [math],
	entries: [],
	can_manage: true,
	...over,
});

describe("jam pelajaran", () => {
	test("hari dengan jam sendiri tidak memakai jam biasa", () => {
		expect(lessonsOf(board(), 1)).toHaveLength(8);
		expect(lessonsOf(board(), 5)).toHaveLength(5);
	});

	test("baris papan menyelipkan istirahat dan menandai hari yang lebih pendek", () => {
		const rows = gridRows(board(), [1, 5]);
		expect(rows.filter((r) => r.kind === "lesson")).toHaveLength(8);
		expect(rows[4]?.kind).toBe("break");
		const last = rows.at(-1);
		expect(last?.kind === "lesson" && last.cells[1]).toBeNull();
	});

	test("bolak-balik antara jam tersimpan dan susunan durasi", () => {
		const plan = planFromSlots(slots);
		expect(slotsFromPlan(plan, "REGULER")).toEqual(slots);
		expect(slots.at(-1)?.ends_minute).toBe(7 * 60 + 8 * 45 + 15);
		const gap = planFromSlots([slot(1), slot(6)]);
		expect(gap.blocks.map((b) => b.label)).toEqual([
			"Jam ke-1",
			"Jeda",
			"Jam ke-6",
		]);
	});

	test("jumlah dan lama jam diubah tanpa menghilangkan istirahat", () => {
		const plan = withLessonMinutes(withLessonCount(defaultPlan(), 6), 40);
		expect(lessonCount(plan)).toBe(6);
		expect(plan.blocks.filter((b) => b.kind === "ISTIRAHAT")).toHaveLength(1);
		expect(planProblem(plan, "hari biasa")).toBeNull();
		expect(
			planProblem({ start: 23 * 60, blocks: plan.blocks }, "Jumat"),
		).toContain("tengah malam");
	});
});

describe("sisa jam dan bentrok", () => {
	test("pekan bergantian dihitung setengah dan sisa dibulatkan ke atas", () => {
		const odd = entry({ schedule_mode: "CYCLE", cycle_length: 2 });
		expect(hoursLeft([], math)).toBe(4);
		expect(hoursLeft([entry({})], math)).toBe(3);
		expect(hoursLeft([entry({}), odd], math)).toBe(3);
		expect(hoursLeft([entry({ assignment_id: null })], math)).toBe(3);
		expect(
			weeksMeet(weeksOf(odd), weeksOf({ ...odd, active_weeks: [2] })),
		).toBe(false);
		expect(
			blockedReason(
				board({ entries: [odd] }),
				lessonOf(math, "EVEN"),
				1,
				slot(1),
			),
		).toBeNull();
		expect(
			blockedReason(
				board({ entries: [odd] }),
				lessonOf(math, "ODD"),
				1,
				slot(1),
			),
		).not.toBeNull();
	});

	test("alasan sel tidak bisa dipakai disebutkan", () => {
		const other = entry({ id: "e2", group_id: "y", group_name: "X B" });
		expect(
			blockedReason(board({ entries: [other] }), lessonOf(math), 1, slot(1)),
		).toBe("Bu Ani mengajar di X B");
		expect(
			blockedReason(
				board({ teacher_days: { t1: [2] } }),
				lessonOf(math),
				1,
				slot(1),
			),
		).toBe("Bu Ani tidak hadir hari Senin");
		const taken = entry({ employee_id: "t2", subject: "Fisika" });
		expect(
			blockedReason(board({ entries: [taken] }), lessonOf(math), 1, slot(1)),
		).toBe("Sudah terisi Fisika");
		expect(blockedReason(board(), lessonOf(math), 1, slot(1))).toBeNull();
	});

	test("dua kelompok siswa boleh belajar bersamaan", () => {
		const boys = { ...math, group_label: "Putra", has_members: true };
		const girls = {
			...boys,
			id: "a2",
			employee_id: "t2",
			group_label: "Putri",
		};
		const state = board({ assignments: [boys, girls], entries: [entry({})] });
		expect(blockedReason(state, lessonOf(girls), 1, slot(1))).toBeNull();
		expect(
			blockedReason(
				state,
				lessonOf({ ...girls, has_members: false }),
				1,
				slot(1),
			),
		).toBe("Sudah terisi Matematika");
	});

	test("tanggal pelajaran mengikuti semester, hari, dan pekannya", () => {
		const period = { starts_on: "2026-07-01", ends_on: "2026-07-31" };
		expect(lessonDates(entry({}), period)).toEqual(["2026-07-06", "2026-07-13", "2026-07-20", "2026-07-27"]);
		const odd = entry({ schedule_mode: "CYCLE", cycle_length: 2, day_of_week: 3 });
		expect(lessonDates(odd, period)).toEqual(["2026-07-01", "2026-07-15", "2026-07-29"]);
		expect(lessonDates({ ...odd, active_weeks: [2] }, period)).toEqual(["2026-07-08", "2026-07-22"]);
		expect(
			lessonDates(entry({ schedule_mode: "CUSTOM_DATES", specific_dates: ["2026-08-01", "2026-07-09"] }), period),
		).toEqual(["2026-07-09"]);
		expect(lessonDates(entry({}), undefined)).toEqual([]);
	});

	test("guru pengganti hanya yang hadir dan tidak mengajar pada tanggal itu", () => {
		const lesson = entry({});
		const other = entry({ id: "lain", employee_id: "t2", group_name: "X B", schedule_mode: "CYCLE", cycle_length: 2 });
		const state = board({
			periods: [{ id: "p", name: "Ganjil", starts_on: "2026-07-01", ends_on: "2026-12-20", is_active: true }],
			entries: [lesson, other],
			teacher_days: { t3: [2] },
		});
		expect(substituteBusy(state, lesson, "t2", "2026-07-06")).toBe("mengajar di X B");
		expect(substituteBusy(state, lesson, "t2", "2026-07-13")).toBeNull();
		expect(substituteBusy(state, lesson, "t3", "2026-07-06")).toBe("tidak hadir hari Senin");
	});

	test("tukar tempat memeriksa kedua guru", () => {
		const mine = entry({});
		const target = entry({
			id: "e2",
			employee_id: "t2",
			teacher: "Pak Budi",
			subject: "Fisika",
			day_of_week: 2,
		});
		const elsewhere = entry({
			id: "e3",
			group_id: "y",
			group_name: "X B",
			employee_id: "t2",
		});
		expect(
			swapBlocked(board({ entries: [mine, target] }), mine, target, slot(1)),
		).toBeNull();
		expect(
			swapBlocked(
				board({ entries: [mine, target, elsewhere] }),
				mine,
				target,
				slot(1),
			),
		).toBe("Pak Budi mengajar di X B");
	});

	test("jadwal di luar jam bel tetap terdaftar", () => {
		const late = entry({ id: "e4", starts_minute: 1000, ends_minute: 1040 });
		const sunday = entry({ id: "e5", day_of_week: 7 });
		expect(
			outsideGrid(board(), [1, 2, 5], [entry({}), late, sunday]).map(
				(e) => e.id,
			),
		).toEqual(["e4", "e5"]);
	});
});

test("mapel ganda wajib diberi nama kelompok", () => {
	const row = {
		key: "1",
		id: null,
		subject_id: "s",
		employee_id: "t",
		weekly_hours: 2,
		group_label: "",
	};
	expect(draftProblem([row])).toBeNull();
	expect(draftProblem([row, { ...row, key: "2" }])).toContain("kelompok");
	expect(
		draftProblem([
			{ ...row, group_label: "Putra" },
			{ ...row, key: "2", group_label: "Putri" },
		]),
	).toBeNull();
	expect(draftProblem([{ ...row, employee_id: "" }])).toContain("guru");
});

describe("ruang", () => {
	const lab = entry({
		id: "lab",
		group_name: "XI A",
		subject: "Kimia",
		room: "Lab  IPA",
	});
	const at = (
		over: Partial<Entry>,
		rooms = [{ name: "Lab IPA", shared: false }],
	) =>
		roomTaken(
			board({ entries: [{ ...lab, ...over }], rooms }),
			{ room: " lab ipa ", weeks: "ODD", day: 1 },
			slot(1),
		)?.id ?? null;

	test("nama ruang disamakan tanpa melihat huruf besar dan spasi", () => {
		expect(at({})).toBe("lab");
		expect(at({ room: "Lab Fisika" })).toBeNull();
		expect(at({ room: null })).toBeNull();
	});
	test("hari, jam, atau pekan lain tidak bentrok", () => {
		expect(at({ day_of_week: 2 })).toBeNull();
		expect(
			at({
				starts_minute: slot(2).starts_minute,
				ends_minute: slot(2).ends_minute,
			}),
		).toBeNull();
		const even = {
			schedule_mode: "CYCLE" as const,
			cycle_length: 2,
			active_weeks: [2],
		};
		expect(at(even)).toBeNull();
		expect(at({ ...even, active_weeks: [1] })).toBe("lab");
	});
	test("pemakaian bersama, lapangan, dan jadwal yang dipindah dilewati", () => {
		expect(at({ room_shared: true })).toBeNull();
		expect(at({}, [{ name: "LAB IPA", shared: true }])).toBeNull();
		expect(
			roomTaken(
				board({ entries: [lab] }),
				{ room: "Lab IPA", weeks: "ALL", day: 1 },
				slot(1),
				["lab"],
			),
		).toBeNull();
	});
});
