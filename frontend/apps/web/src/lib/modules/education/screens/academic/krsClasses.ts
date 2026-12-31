// Shapes and small rules of picking the classes of a study plan. The server checks them again.
import { minutesToClock } from "../../../../shared/core/format";
import { DAY_NAMES } from "../../../../shared/core/labels";

export interface ClassOption {
	id: string;
	class_code: string;
	course_id: string;
	course_code: string;
	course_name: string;
	credits: number;
	/** Semester the curriculum puts the course in. */
	semester_no: number | null;
	lecturer_name: string | null;
	day_of_week: number | null;
	starts_minute: number | null;
	ends_minute: number | null;
	/** A note, e.g. a block course. */
	schedule_label: string | null;
	room: string | null;
	capacity: number;
	/** Seats in use, the student's own included. */
	taken: number;
	chosen: boolean;
	missing_prerequisite: string | null;
}

export interface KrsClasses {
	id: string;
	title: string;
	/** Dosen PA; `null` when the student has none yet. */
	advisor_name: string | null;
	status: string;
	editable: boolean;
	total_sks: number;
	max_sks: number;
	last_gpa: number | null;
	classes: ClassOption[];
}

export const creditsOf = (
	classes: readonly ClassOption[],
	chosen: ReadonlySet<string>,
): number =>
	classes.reduce((sum, one) => sum + (chosen.has(one.id) ? one.credits : 0), 0);

const overlap = (a: ClassOption, b: ClassOption): boolean =>
	a.day_of_week !== null &&
	a.day_of_week === b.day_of_week &&
	Number(a.starts_minute) < Number(b.ends_minute) &&
	Number(b.starts_minute) < Number(a.ends_minute);

/** "Senin 08.00–09.40 · Kuliah blok"; empty when nothing is filled in. */
export const scheduleText = (one: ClassOption): string =>
	[
		one.day_of_week !== null &&
			`${DAY_NAMES[one.day_of_week % 7]} ${minutesToClock(one.starts_minute)}–${minutesToClock(one.ends_minute)}`,
		one.schedule_label,
	]
		.filter(Boolean)
		.join(" · ");

/** Rooms are typed as "101" and as "Ruang 101"; both read the same here. */
export const roomText = (room: string | null): string =>
	room ? (/^\p{L}{3}/u.test(room) ? room : `Ruang ${room}`) : "";

/** Why this class cannot be ticked now; `null` when it can. */
export function whyNot(
	one: ClassOption,
	classes: readonly ClassOption[],
	chosen: ReadonlySet<string>,
	max: number,
): string | null {
	if (chosen.has(one.id)) return null;
	if (one.missing_prerequisite)
		return `Prasyarat ${one.missing_prerequisite} belum lulus`;
	const other = classes.find(
		({ id, course_id }) => course_id === one.course_id && chosen.has(id),
	);
	if (other) return `Sudah dipilih di kelas ${other.class_code}`;
	const clash = classes.find((o) => chosen.has(o.id) && overlap(one, o));
	if (clash) return `Jamnya bentrok dengan ${clash.course_name}`;
	if (!one.chosen && one.taken >= one.capacity) return "Kelas penuh";
	if (creditsOf(classes, chosen) + one.credits > max)
		return `Melebihi batas ${max} SKS`;
	return null;
}

/** "2 kelas ditambah, 1 dilepas"; empty when nothing changed. */
export function changeText(
	classes: readonly ClassOption[],
	chosen: ReadonlySet<string>,
): string {
	const added = classes.filter((o) => !o.chosen && chosen.has(o.id)).length;
	const dropped = classes.filter((o) => o.chosen && !chosen.has(o.id)).length;
	return [
		added ? `${added} kelas ditambah` : "",
		dropped ? `${dropped} kelas dilepas` : "",
	]
		.filter(Boolean)
		.join(", ");
}

/** Classes whose course, code, or lecturer holds the text. */
export function found(
	classes: readonly ClassOption[],
	search: string,
): ClassOption[] {
	const text = search.trim().toLowerCase();
	return classes.filter((o) =>
		`${o.course_code} ${o.course_name} ${o.class_code} ${o.lecturer_name ?? ""}`
			.toLowerCase()
			.includes(text),
	);
}
