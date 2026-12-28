// Print data of one report card, the same from the staff and the portal route.
interface SubjectLine {
	subject: string;
	score: number | null;
	kktp: number | null;
	narrative: string | null;
}
export interface ReportCardData {
	status: string;
	published_at: string | null;
	payload: Record<string, unknown>;
	period_name: string;
	template: { name: string; format: string };
	student: { full_name: string; nis: string | null; nisn: string | null };
	study_group: string | null;
	homeroom_teacher: string | null;
	subjects: SubjectLine[];
	extracurriculars: { name: string; predicate: string; note: string | null }[];
	cocurricular: {
		theme: string;
		dimension: string;
		level: string;
		note: string | null;
	}[];
}

/** Everyone in a class, with the state of their report card for the semester of the class. */
export interface ClassCards {
	class_name: string;
	principal_name: string | null;
	students: {
		student_id: string;
		full_name: string;
		nis: string | null;
		subjects: number;
		status: string | null;
	}[];
}
