import type { ClassRoster } from "../academic/classMembers";

export interface HalaqahRoster {
	name: string;
	students: {
		student_id: string;
		full_name: string;
		nis: string | null;
		member: boolean;
		other_halaqah: string | null;
	}[];
}

/** A halaqah has no quota, and joining one takes nobody out of another. */
export const rosterOf = ({ name, students }: HalaqahRoster): ClassRoster => ({
	class_name: name,
	quota: null,
	homeroom: false,
	students: students.map(({ other_halaqah, ...student }) => ({
		...student,
		other_class: other_halaqah,
		last_class: null,
	})),
});
