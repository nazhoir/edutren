// Shapes and small rules of dividing one class over several teachers.
export interface RosterGroup {
	assignment_id: string;
	label: string | null;
	teacher: string | null;
}

export interface Roster {
	class_name: string;
	subject: string;
	groups: RosterGroup[];
	students: {
		student_id: string;
		full_name: string;
		nis: string | null;
		assignment_id: string | null;
	}[];
}

export const groupName = (group: RosterGroup): string =>
	group.label || group.teacher || "Kelompok tanpa nama";

/**
 * Groups still without students while another group has some. The timetable reads an empty group
 * as the whole class, so it cannot share an hour with the others.
 */
export function emptyGroups(
	groups: RosterGroup[],
	placed: Record<string, string>,
): RosterGroup[] {
	const filled = new Set(Object.values(placed));
	return filled.size && groups.length > 1
		? groups.filter((group) => !filled.has(group.assignment_id))
		: [];
}
