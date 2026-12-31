// Shapes and small rules of picking the classes of a study plan. The server checks them again.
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

/** Why this class cannot be ticked now; `null` when it can. */
export function whyNot(
	one: ClassOption,
	classes: readonly ClassOption[],
	chosen: ReadonlySet<string>,
	max: number,
): string | null {
	if (chosen.has(one.id)) return null;
	const other = classes.find(
		({ id, course_id }) => course_id === one.course_id && chosen.has(id),
	);
	if (other) return `Sudah dipilih di kelas ${other.class_code}`;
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
