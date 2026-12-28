// Shapes and small rules of filling a class, or another group of students.
export interface ClassStudent {
	student_id: string;
	full_name: string;
	nis: string | null;
	member: boolean;
	/** Home class in the same semester, when it is another class. */
	other_class: string | null;
	/** Home class of an earlier semester. */
	last_class: string | null;
}

export interface ClassRoster {
	class_name: string;
	/** `null` for a group without a limit. */
	quota: number | null;
	/** A student is in one home class at a time. */
	homeroom: boolean;
	students: ClassStudent[];
}

export type Show = "open" | "members" | "all";

/** Joining a home class takes the student out of the one they are in now. */
export const moves = (roster: ClassRoster, student: ClassStudent): boolean =>
	roster.homeroom && !student.member && !!student.other_class;

/** Members first, then by name as the server sorted them. */
export const membersFirst = (students: ClassStudent[]): ClassStudent[] => [
	...students.filter((s) => s.member),
	...students.filter((s) => !s.member),
];

/** What the list shows; the search also finds a class name, to pull in last year's class. */
export function listed(
	roster: ClassRoster,
	show: Show,
	search: string,
): ClassStudent[] {
	const needle = search.trim().toLowerCase();
	return roster.students.filter((s) => {
		if (show === "members" && !s.member) return false;
		if (show === "open" && moves(roster, s)) return false;
		return (
			!needle ||
			[s.full_name, s.nis, s.other_class, s.last_class].some((text) =>
				text?.toLowerCase().includes(needle),
			)
		);
	});
}

export interface Changes {
	add: string[];
	transfer: string[];
	remove: string[];
}

/** Only the difference is sent, so two people can fill one class at the same time. */
export function changesOf(
	roster: ClassRoster,
	chosen: ReadonlySet<string>,
): Changes {
	const changes: Changes = { add: [], transfer: [], remove: [] };
	for (const s of roster.students) {
		if (chosen.has(s.student_id) === s.member) continue;
		if (s.member) changes.remove.push(s.student_id);
		else if (moves(roster, s)) changes.transfer.push(s.student_id);
		else changes.add.push(s.student_id);
	}
	return changes;
}

/** "5 masuk, 2 pindah, 1 keluar"; empty when nothing changed. */
export const changeText = ({ add, transfer, remove }: Changes): string =>
	[
		add.length && `${add.length} masuk`,
		transfer.length && `${transfer.length} pindah`,
		remove.length && `${remove.length} keluar`,
	]
		.filter(Boolean)
		.join(", ");
