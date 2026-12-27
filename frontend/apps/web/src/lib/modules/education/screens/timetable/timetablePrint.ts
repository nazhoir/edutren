// What a printed timetable shows: the whole school in one table, or the week of one class or
// one teacher per page.
import {
	type PrintProfile,
	type ResolvedLayout,
	resolveLayout,
} from "../../../../print/profile";
import {
	type Board,
	clockRange,
	dayName,
	type Entry,
	entriesIn,
	type Group,
	outsideGrid,
	type Slot,
	slotsOf,
	weeksLabel,
	weeksOf,
} from "./timetable";

export type PrintScope = "school" | "class" | "teacher";
export type CellStyle = "names" | "codes";

/** Wall charts are wide, so the sheet lies down and keeps only a small margin. */
export function timetableLayout(profile: PrintProfile): ResolvedLayout {
	const base = resolveLayout(profile, "general");
	const margin = (mm: number) => Math.min(mm, 10);
	return {
		...base,
		orientation: "landscape",
		widthMm: Math.max(base.widthMm, base.heightMm),
		heightMm: Math.min(base.widthMm, base.heightMm),
		margin: {
			top: margin(base.margin.top),
			right: margin(base.margin.right),
			bottom: margin(base.margin.bottom),
			left: margin(base.margin.left),
		},
		fontSizePt: Math.min(base.fontSizePt, 9),
		lineHeight: 1.25,
	};
}

/** Room for the day, the lesson number, and the clock in front of the class columns. */
const LEAD_MM = 34;
/** Narrowest class column that still reads well. */
const COLUMN_MM: Record<CellStyle, number> = { names: 27, codes: 13 };

/** Classes per table: what fits beside each other, spread evenly over the tables. */
export function classTables(
	groups: Group[],
	style: CellStyle,
	layout: ResolvedLayout,
): Group[][] {
	if (!groups.length) return [];
	const width =
		layout.widthMm - layout.margin.left - layout.margin.right - LEAD_MM;
	const fit = Math.max(1, Math.floor(width / COLUMN_MM[style]));
	const tables = Math.ceil(groups.length / fit);
	const size = Math.ceil(groups.length / tables);
	return Array.from({ length: tables }, (_, i) =>
		groups.slice(i * size, (i + 1) * size),
	).filter((part) => part.length);
}

/** The board without the days nobody teaches, so a free Saturday takes no paper. */
export function withTeachingDays(board: Board): Board {
	const days = board.school_days.filter((day) =>
		board.entries.some((e) => e.day_of_week === day),
	);
	return days.length ? { ...board, school_days: days } : board;
}

export type SchoolRow =
	| { kind: "lesson"; number: number; time: string; cells: Entry[][] }
	| { kind: "break"; label: string; time: string };

export interface SchoolDay {
	day: number;
	name: string;
	rows: SchoolRow[];
}

/** Every lesson hour of every school day, with one cell per class. */
export function schoolTable(board: Board, groups: Group[]): SchoolDay[] {
	return board.school_days
		.map((day) => {
			let number = 0;
			const rows = slotsOf(board, day).map((slot: Slot): SchoolRow => {
				const time = clockRange(slot.starts_minute, slot.ends_minute);
				if (slot.kind !== "PELAJARAN")
					return { kind: "break", label: slot.label, time };
				number += 1;
				const here = entriesIn(board.entries, day, slot);
				return {
					kind: "lesson",
					number,
					time,
					cells: groups.map((g) => here.filter((e) => e.group_id === g.id)),
				};
			});
			return { day, name: dayName(day), rows };
		})
		.filter(({ rows }) => rows.length);
}

const subjectOf = (board: Board, entry: Entry) => {
	const own = board.assignments.find((a) => a.id === entry.assignment_id);
	const name = entry.subject.trim().toLowerCase();
	return (
		board.subjects.find((s) => s.id === own?.subject_id) ??
		board.subjects.find((s) => s.name.trim().toLowerCase() === name)
	);
};

/** "MTK / 12"; a subject or teacher without a code keeps its name. */
export function codeText(board: Board, entry: Entry): string {
	const subject = subjectOf(board, entry)?.code || entry.subject;
	const teacher = entry.employee_id
		? board.teacher_codes[entry.employee_id] || entry.teacher
		: entry.teacher;
	return teacher ? `${subject} / ${teacher}` : subject;
}

export interface CodeRow {
	code: string;
	name: string;
}

const byCode = (a: CodeRow, b: CodeRow) =>
	a.code.localeCompare(b.code, "id", { numeric: true }) ||
	a.name.localeCompare(b.name, "id");

/** The codes that appear in the table, for the list underneath it. */
export function codeList(
	board: Board,
	entries: Entry[],
): { subjects: CodeRow[]; teachers: CodeRow[] } {
	const subjects = new Map<string, CodeRow>();
	const teachers = new Map<string, CodeRow>();
	for (const entry of entries) {
		const subject = subjectOf(board, entry);
		if (subject?.code)
			subjects.set(subject.id, { code: subject.code, name: subject.name });
		const code = entry.employee_id && board.teacher_codes[entry.employee_id];
		if (entry.employee_id && code)
			teachers.set(entry.employee_id, { code, name: entry.teacher ?? "" });
	}
	return {
		subjects: [...subjects.values()].sort(byCode),
		teachers: [...teachers.values()].sort(byCode),
	};
}

/** "ganjil" fits a narrow cell where "Pekan ganjil" does not. */
export function shortWeeks(entry: Entry): string | null {
	const weeks = weeksOf(entry);
	if (weeks === "ODD") return "ganjil";
	if (weeks === "EVEN") return "genap";
	return weeksLabel(entry);
}

export interface TimetablePage {
	id: string;
	title: string;
	entries: Entry[];
}

/** One page per class or per teacher; `id` narrows it to one of them. */
export function weekPages(
	board: Board,
	scope: "class" | "teacher",
	id = "",
): TimetablePage[] {
	const pages: TimetablePage[] =
		scope === "class"
			? board.groups.map((g) => ({
					id: g.id,
					title: g.name,
					entries: board.entries.filter((e) => e.group_id === g.id),
				}))
			: board.teachers.map((t) => ({
					id: t.id,
					title: t.name,
					entries: board.entries.filter((e) => e.employee_id === t.id),
				}));
	return pages.filter((page) =>
		id ? page.id === id : page.entries.length > 0,
	);
}

/** Lessons that no hour of the table can show, written out in full. */
export const outsideText = (board: Board, entries: Entry[]): string[] =>
	outsideGrid(board, board.school_days, entries).map((e) => {
		const when =
			e.schedule_mode === "CUSTOM_DATES"
				? "tanggal tertentu"
				: dayName(e.day_of_week);
		return `${e.group_name}, ${when} ${clockRange(e.starts_minute, e.ends_minute)}: ${e.subject}${e.teacher ? ` (${e.teacher})` : ""}`;
	});
