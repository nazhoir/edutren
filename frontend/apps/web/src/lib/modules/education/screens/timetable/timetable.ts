// Timetable rules shared by the board, the teaching-hours table, and the bell-time editor.
// They mirror `mod-academic/src/timetable.rs`; the server still has the last word.

export interface Period {
	id: string;
	name: string;
	starts_on: string;
	ends_on: string;
	is_active: boolean;
}

export type SlotKind =
	"PELAJARAN" | "ISTIRAHAT" | "UPACARA" | "SHOLAT" | "NGAJI";

export interface Slot {
	day_group: string;
	label: string;
	starts_minute: number;
	ends_minute: number;
	kind: SlotKind;
}

export interface Assignment {
	id: string;
	group_id: string;
	subject_id: string;
	subject: string;
	employee_id: string;
	teacher: string;
	weekly_hours: number;
	group_label: string | null;
	has_members: boolean;
	member_count: number;
}

export interface Entry {
	id: string;
	period_id: string;
	group_id: string;
	group_name: string;
	assignment_id: string | null;
	subject: string;
	employee_id: string | null;
	teacher: string | null;
	group_label: string | null;
	day_of_week: number;
	starts_minute: number;
	ends_minute: number;
	room: string | null;
	/** Several classes use the room at this hour, on purpose. */
	room_shared: boolean;
	schedule_mode: "EVERY_WEEK" | "CYCLE" | "CUSTOM_DATES";
	cycle_length: number;
	active_weeks: number[];
	cycle_anchor_date: string | null;
	specific_dates: string[];
	week_label: string | null;
}

export interface Group {
	id: string;
	name: string;
	grade: string;
}
export interface Subject {
	id: string;
	code: string;
	name: string;
	weekly_hours: number;
}
export interface Teacher {
	id: string;
	name: string;
}

export interface Room {
	name: string;
	/** A field or prayer hall: several classes at once are normal. */
	shared: boolean;
}

export interface Board {
	period_id: string | null;
	periods: Period[];
	school_days: number[];
	slots: Slot[];
	groups: Group[];
	subjects: Subject[];
	teachers: Teacher[];
	teacher_days: Record<string, number[]>;
	/** Short code per teacher for the printed timetable; missing until they teach something. */
	teacher_codes: Record<string, string>;
	rooms: Room[];
	assignments: Assignment[];
	entries: Entry[];
	/** The role may change the timetable; teachers only read it. */
	can_manage: boolean;
}

export type Weeks = "ALL" | "ODD" | "EVEN";

export const DEFAULT_DAYS = "REGULER";
export const DAY_NAMES = [
	"Senin",
	"Selasa",
	"Rabu",
	"Kamis",
	"Jumat",
	"Sabtu",
	"Minggu",
];
export const DAY_GROUPS = [
	"SENIN",
	"SELASA",
	"RABU",
	"KAMIS",
	"JUMAT",
	"SABTU",
	"MINGGU",
];
export const dayName = (day: number) => DAY_NAMES[day - 1] ?? "";

export const KIND_LABEL: Record<SlotKind, string> = {
	PELAJARAN: "Pelajaran",
	ISTIRAHAT: "Istirahat",
	UPACARA: "Upacara",
	SHOLAT: "Salat",
	NGAJI: "Mengaji",
};

export function clock(minute: number): string {
	return `${String(Math.floor(minute / 60)).padStart(2, "0")}.${String(minute % 60).padStart(2, "0")}`;
}
export const clockRange = (from: number, to: number) =>
	`${clock(from)}–${clock(to)}`;

// ------------------------------------------------------------------ bell times

/** All slots of a weekday: its own bell times when it has them, otherwise the usual ones. */
export function slotsOf(board: Pick<Board, "slots">, day: number): Slot[] {
	const own = board.slots.filter((s) => s.day_group === DAY_GROUPS[day - 1]);
	const rows = own.length
		? own
		: board.slots.filter((s) => s.day_group === DEFAULT_DAYS);
	return [...rows].sort((a, b) => a.starts_minute - b.starts_minute);
}

export const lessonsOf = (board: Pick<Board, "slots">, day: number): Slot[] =>
	slotsOf(board, day).filter((s) => s.kind === "PELAJARAN");

export type GridRow =
	| { kind: "lesson"; number: number; cells: (Slot | null)[] }
	| { kind: "break"; key: string; cells: Slot[][] };

/** Board rows: lesson 1, 2, … with the breaks that fall between them on each day. */
export function gridRows(
	board: Pick<Board, "slots">,
	days: number[],
): GridRow[] {
	const perDay = days.map((day) => {
		const lessons: Slot[] = [];
		const gaps: Slot[][] = [[]];
		for (const slot of slotsOf(board, day)) {
			if (slot.kind === "PELAJARAN") {
				lessons.push(slot);
				gaps.push([]);
			} else {
				gaps[gaps.length - 1]?.push(slot);
			}
		}
		return { lessons, gaps };
	});
	const longest = Math.max(0, ...perDay.map((d) => d.lessons.length));
	const rows: GridRow[] = [];
	for (let i = 0; i <= longest; i++) {
		const breaks = perDay.map((d) => d.gaps[i] ?? []);
		if (breaks.some((cell) => cell.length))
			rows.push({ kind: "break", key: `b${i}`, cells: breaks });
		if (i < longest)
			rows.push({
				kind: "lesson",
				number: i + 1,
				cells: perDay.map((d) => d.lessons[i] ?? null),
			});
	}
	return rows;
}

// ------------------------------------------------------------------ entries

export function weeksOf(entry: Entry): Weeks | null {
	if (entry.schedule_mode === "EVERY_WEEK") return "ALL";
	if (
		entry.schedule_mode === "CYCLE" &&
		entry.cycle_length === 2 &&
		entry.active_weeks.length === 1
	)
		return entry.active_weeks[0] === 1 ? "ODD" : "EVEN";
	return null;
}

export function weeksLabel(entry: Entry): string | null {
	const weeks = weeksOf(entry);
	if (weeks === "ALL") return null;
	if (weeks === "ODD") return "Pekan ganjil";
	if (weeks === "EVEN") return "Pekan genap";
	if (entry.schedule_mode === "CUSTOM_DATES") return "Tanggal tertentu";
	return entry.week_label ?? `Pekan ke-${entry.active_weeks.join(", ")}`;
}

/** Share of the weeks an entry runs: 1 every week, 0.5 every other week. */
export function weight(entry: Entry): number {
	if (entry.schedule_mode === "CUSTOM_DATES") return 0;
	if (entry.schedule_mode === "CYCLE")
		return entry.active_weeks.length / Math.max(1, entry.cycle_length);
	return 1;
}

export function belongsTo(entry: Entry, a: Assignment): boolean {
	if (entry.assignment_id) return entry.assignment_id === a.id;
	return (
		entry.group_id === a.group_id &&
		entry.subject.trim().toLowerCase() === a.subject.trim().toLowerCase() &&
		(entry.employee_id === null || entry.employee_id === a.employee_id)
	);
}

export const placedHours = (entries: Entry[], a: Assignment): number =>
	entries.filter((e) => belongsTo(e, a)).reduce((sum, e) => sum + weight(e), 0);

/** Lesson hours still to be placed; the automatic filling uses the same rounding. */
export const hoursLeft = (entries: Entry[], a: Assignment): number =>
	Math.max(0, Math.ceil(a.weekly_hours - placedHours(entries, a)));

const overlaps = (
	a: { starts_minute: number; ends_minute: number },
	b: { starts_minute: number; ends_minute: number },
) => a.starts_minute < b.ends_minute && a.ends_minute > b.starts_minute;

/** Do two patterns ever fall in the same week? Unknown patterns count as "yes". */
export const weeksMeet = (a: Weeks | null, b: Weeks | null): boolean =>
	!a || !b || a === "ALL" || b === "ALL" || a === b;

export const entriesIn = (
	entries: Entry[],
	day: number,
	slot: Pick<Slot, "starts_minute" | "ends_minute">,
): Entry[] =>
	entries.filter(
		(e) =>
			e.day_of_week === day &&
			e.schedule_mode !== "CUSTOM_DATES" &&
			overlaps(e, slot),
	);

/** Entries that no lesson hour on the board shows (other hours, other days, set dates). */
export function outsideGrid(
	board: Pick<Board, "slots">,
	days: number[],
	entries: Entry[],
): Entry[] {
	return entries.filter(
		(e) =>
			e.schedule_mode === "CUSTOM_DATES" ||
			!days.includes(e.day_of_week) ||
			!lessonsOf(board, e.day_of_week).some((slot) => overlaps(e, slot)),
	);
}

export interface Lesson {
	group_id: string;
	employee_id: string | null;
	teacher: string | null;
	/** Only the chosen weeks count; a lesson without a pattern runs every week. */
	weeks?: Weeks;
	/** Students are split over several teachers, so classmates may be taught in parallel. */
	split?: boolean;
}

export const lessonOf = (a: Assignment, weeks: Weeks = "ALL"): Lesson => ({
	group_id: a.group_id,
	employee_id: a.employee_id,
	teacher: a.teacher,
	weeks,
	split: Boolean(a.group_label) && a.has_members,
});

export function lessonOfEntry(board: Board, entry: Entry): Lesson {
	const own = board.assignments.find((a) => a.id === entry.assignment_id);
	return {
		group_id: entry.group_id,
		employee_id: entry.employee_id,
		teacher: entry.teacher,
		weeks: weeksOf(entry) ?? "ALL",
		split: Boolean(own?.group_label) && Boolean(own?.has_members),
	};
}

/**
 * Why a lesson cannot take this hour, or `null` when it can. `ignore` holds the entries
 * that are being moved away.
 */
export function blockedReason(
	board: Board,
	lesson: Lesson,
	day: number,
	slot: Slot,
	ignore: string[] = [],
): string | null {
	const present = lesson.employee_id
		? board.teacher_days[lesson.employee_id]
		: undefined;
	if (present?.length && !present.includes(day))
		return `${lesson.teacher ?? "Guru"} tidak hadir hari ${dayName(day)}`;
	const busy = entriesIn(board.entries, day, slot).filter(
		(e) =>
			!ignore.includes(e.id) && weeksMeet(lesson.weeks ?? "ALL", weeksOf(e)),
	);
	const teaching = busy.find(
		(e) => lesson.employee_id && e.employee_id === lesson.employee_id,
	);
	if (teaching)
		return teaching.group_id === lesson.group_id
			? `Sudah terisi ${teaching.subject}`
			: `${lesson.teacher ?? "Guru"} mengajar di ${teaching.group_name}`;
	const taken = busy.find(
		(e) =>
			e.group_id === lesson.group_id &&
			!(lesson.split && lessonOfEntry(board, e).split),
	);
	return taken ? `Sudah terisi ${taken.subject}` : null;
}

const roomKey = (room: string | null): string =>
	(room ?? "").trim().replace(/\s+/g, " ").toLowerCase();

/** The class already using a room at this hour, or `null` when the room is free. */
export function roomTaken(
	board: Board,
	use: { room: string | null; weeks: Weeks | null; day: number },
	hour: Pick<Slot, "starts_minute" | "ends_minute">,
	ignore: string[] = [],
): Entry | null {
	const key = roomKey(use.room);
	if (!key || board.rooms.some((r) => r.shared && roomKey(r.name) === key))
		return null;
	return (
		entriesIn(board.entries, use.day, hour).find(
			(e) =>
				!ignore.includes(e.id) &&
				!e.room_shared &&
				roomKey(e.room) === key &&
				weeksMeet(use.weeks, weeksOf(e)),
		) ?? null
	);
}

/** One sentence naming who is in the room, for hints and questions. */
export const roomTakenText = (room: string, by: Entry): string =>
	`${room.trim()} dipakai ${by.group_name} (${by.subject}) pada jam ini.`;

/** Why two entries cannot trade places, or `null` when they can. */
export function swapBlocked(
	board: Board,
	moving: Entry,
	target: Entry,
	targetSlot: Slot,
): string | null {
	const ignore = [moving.id, target.id];
	const from: Slot = {
		day_group: "",
		label: "",
		kind: "PELAJARAN",
		starts_minute: moving.starts_minute,
		ends_minute: moving.ends_minute,
	};
	return (
		blockedReason(
			board,
			lessonOfEntry(board, moving),
			target.day_of_week,
			targetSlot,
			ignore,
		) ??
		blockedReason(
			board,
			lessonOfEntry(board, target),
			moving.day_of_week,
			from,
			ignore,
		)
	);
}

export const UNPLACED_REASON: Record<string, string> = {
	CLASS_FULL: "jam pelajaran kelas ini sudah penuh",
	TEACHER_FULL: "guru tidak punya jam kosong lagi",
	CLASH: "jam kosong guru dan kelas tidak bertemu",
};

const DAY_MS = 86_400_000;
const dayNumber = (iso: string) => Date.parse(`${iso}T00:00:00Z`) / DAY_MS;

/** Every date a lesson takes place in its semester; the server counts the same way. */
export function lessonDates(
	entry: Entry,
	period: Pick<Period, "starts_on" | "ends_on"> | undefined,
): string[] {
	if (!period) return [];
	if (entry.schedule_mode === "CUSTOM_DATES")
		return entry.specific_dates
			.filter((d) => d >= period.starts_on && d <= period.ends_on)
			.sort();
	const first = dayNumber(period.starts_on);
	const last = dayNumber(period.ends_on);
	const base = dayNumber(entry.cycle_anchor_date ?? period.starts_on);
	const cycle =
		entry.schedule_mode === "CYCLE" ? Math.max(1, entry.cycle_length) : 1;
	const dates: string[] = [];
	// Day 0 (1 January 1970) was a Thursday.
	const weekday = ((first + 3) % 7) + 1;
	for (let at = first + ((entry.day_of_week - weekday + 7) % 7); at <= last; at += 7) {
		const week = Math.floor((at - base) / 7);
		const turn = (((week % cycle) + cycle) % cycle) + 1;
		if (cycle === 1 || entry.active_weeks.includes(turn))
			dates.push(new Date(at * DAY_MS).toISOString().slice(0, 10));
	}
	return dates;
}

/** Why a teacher cannot take over a lesson on this date, or `null` when they can. */
export function substituteBusy(
	board: Board,
	entry: Entry,
	teacherId: string,
	date: string,
): string | null {
	const weekday = ((dayNumber(date) + 3) % 7) + 1;
	const present = board.teacher_days[teacherId];
	if (present?.length && !present.includes(weekday))
		return `tidak hadir hari ${dayName(weekday)}`;
	const lesson = board.entries.find(
		(e) =>
			e.id !== entry.id &&
			e.employee_id === teacherId &&
			e.starts_minute < entry.ends_minute &&
			e.ends_minute > entry.starts_minute &&
			lessonDates(e, board.periods.find((p) => p.id === e.period_id)).includes(date),
	);
	return lesson ? `mengajar di ${lesson.group_name}` : null;
}

// ------------------------------------------------------------------ bell-time editor

export interface Block {
	kind: SlotKind;
	label: string;
	minutes: number;
}
/** One day's bell times as a start plus durations: changing one shifts the rest. */
export interface DayPlan {
	start: number;
	blocks: Block[];
}

export function planFromSlots(slots: Slot[]): DayPlan {
	const rows = [...slots].sort((a, b) => a.starts_minute - b.starts_minute);
	const start = rows[0]?.starts_minute ?? 7 * 60;
	const blocks: Block[] = [];
	let at = start;
	for (const row of rows) {
		if (row.starts_minute > at)
			blocks.push({
				kind: "ISTIRAHAT",
				label: "Jeda",
				minutes: row.starts_minute - at,
			});
		blocks.push({
			kind: row.kind,
			label: row.label,
			minutes: row.ends_minute - row.starts_minute,
		});
		at = row.ends_minute;
	}
	return { start, blocks };
}

export function defaultPlan(): DayPlan {
	const lesson: Block = { kind: "PELAJARAN", label: "", minutes: 45 };
	const rest = (label: string, minutes: number): Block => ({
		kind: "ISTIRAHAT",
		label,
		minutes,
	});
	return {
		start: 7 * 60,
		blocks: [
			...Array.from({ length: 4 }, () => ({ ...lesson })),
			rest("Istirahat", 15),
			...Array.from({ length: 4 }, () => ({ ...lesson })),
		],
	};
}

/** Lessons are always named after their number, so the label never disagrees with the order. */
export function slotsFromPlan(plan: DayPlan, dayGroup: string): Slot[] {
	let at = plan.start;
	let lesson = 0;
	return plan.blocks.map((block) => {
		const starts = at;
		at += block.minutes;
		if (block.kind === "PELAJARAN") lesson += 1;
		return {
			day_group: dayGroup,
			label:
				block.kind === "PELAJARAN"
					? `Jam ke-${lesson}`
					: block.label.trim() || KIND_LABEL[block.kind],
			starts_minute: starts,
			ends_minute: at,
			kind: block.kind,
		};
	});
}

export const lessonCount = (plan: DayPlan) =>
	plan.blocks.filter((b) => b.kind === "PELAJARAN").length;

/** The most common lesson length, shown in the "one lesson hour" field. */
export function lessonMinutes(plan: DayPlan): number {
	const counts = new Map<number, number>();
	for (const b of plan.blocks)
		if (b.kind === "PELAJARAN")
			counts.set(b.minutes, (counts.get(b.minutes) ?? 0) + 1);
	return [...counts.entries()].sort((a, b) => b[1] - a[1])[0]?.[0] ?? 45;
}

export function withLessonMinutes(plan: DayPlan, minutes: number): DayPlan {
	return {
		...plan,
		blocks: plan.blocks.map((b) =>
			b.kind === "PELAJARAN" ? { ...b, minutes } : b,
		),
	};
}

export function withLessonCount(plan: DayPlan, count: number): DayPlan {
	const blocks = [...plan.blocks];
	const minutes = lessonMinutes(plan);
	let current = lessonCount(plan);
	while (current < count) {
		blocks.push({ kind: "PELAJARAN", label: "", minutes });
		current += 1;
	}
	while (current > count) {
		const last = blocks.findLastIndex((b) => b.kind === "PELAJARAN");
		blocks.splice(last, 1);
		current -= 1;
	}
	return { ...plan, blocks };
}

export function planProblem(plan: DayPlan, name: string): string | null {
	if (lessonCount(plan) === 0 && name === "hari biasa")
		return "Isi minimal satu jam pelajaran.";
	if (plan.blocks.some((b) => !Number.isInteger(b.minutes) || b.minutes < 5))
		return `Lama setiap baris pada ${name} minimal 5 menit.`;
	const end = plan.start + plan.blocks.reduce((sum, b) => sum + b.minutes, 0);
	if (end > 24 * 60) return `Jam pada ${name} melewati tengah malam.`;
	if (plan.blocks.length > 40) return `${name} maksimal 40 baris.`;
	return null;
}

// ------------------------------------------------------------------ teaching hours

export interface AssignmentDraft {
	key: string;
	id: string | null;
	subject_id: string;
	employee_id: string;
	weekly_hours: number;
	group_label: string;
}

export function draftProblem(rows: AssignmentDraft[]): string | null {
	for (const row of rows) {
		if (!row.subject_id) return "Pilih mata pelajaran di setiap baris.";
		if (!row.employee_id) return "Pilih guru di setiap baris.";
		if (
			!Number.isInteger(row.weekly_hours) ||
			row.weekly_hours < 1 ||
			row.weekly_hours > 60
		)
			return "Jam per pekan diisi 1 sampai 60.";
	}
	for (const row of rows) {
		const same = rows.filter((r) => r.subject_id === row.subject_id);
		const labels = new Set(same.map((r) => r.group_label.trim().toLowerCase()));
		if (same.length > 1 && (labels.size < same.length || labels.has("")))
			return "Mapel yang diajar lebih dari satu guru perlu nama kelompok yang berbeda, misalnya Putra dan Putri.";
	}
	return null;
}
