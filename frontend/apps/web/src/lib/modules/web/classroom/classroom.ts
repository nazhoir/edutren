// What a student's online class holds, as `GET /portal/elearning/courses/{id}` sends it.
import { dateTimeShortId } from "../../../shared/core/format";

export interface Lesson {
	id: string;
	title: string;
	content: { materi?: string; tautan?: string } | null;
}

export interface Task {
	id: string;
	title: string;
	instructions: string | null;
	due_at: string | null;
	max_score: number;
	submitted_at: string | null;
	status: string | null;
	answer_text: string | null;
	file_key: string | null;
	score: number | null;
	feedback: string | null;
}

export interface Quiz {
	id: string;
	title: string;
	quiz_type: string;
	kktp: number;
	question_count: number;
	starts_at: string | null;
	ends_at: string | null;
	duration_minutes: number | null;
	session_id: string;
	status: string | null;
	score: number | null;
}

export interface ClassroomData {
	id: string;
	title: string;
	subject: string;
	description: string | null;
	status: string;
	student_name: string;
	/** The account is the student, so it may hand in work. */
	own: boolean;
	lessons: Lesson[];
	tasks: Task[];
	quizzes: Quiz[];
	notices: { id: string; title: string; body: string; created_at: string }[];
}

/** Only web addresses become a link; anything else stays text. */
export function webLink(value: string | undefined): string | null {
	const text = value?.trim() ?? "";
	return /^https?:\/\/\S+$/i.test(text) ? text : null;
}

/** Where the student stands with a task, and whether work can still be handed in. */
export function taskState(
	task: Task,
	now: number,
): { text: string; open: boolean; late: boolean } {
	const late = Boolean(task.due_at) && Date.parse(task.due_at as string) < now;
	if (task.status === "GRADED") return { text: "Sudah dinilai", open: false, late };
	if (task.submitted_at)
		return {
			text: `${task.status === "LATE" ? "Dikumpulkan terlambat" : "Dikumpulkan"} ${dateTimeShortId(task.submitted_at)}`,
			open: true,
			late,
		};
	return {
		text: late
			? "Lewat batas waktu. Masih bisa dikumpulkan, tetapi dicatat terlambat."
			: "Belum dikumpulkan",
		open: true,
		late,
	};
}

/** Where the student stands with a quiz; `open` while it can be started or continued. */
export function quizState(
	quiz: Quiz,
	now: number,
): { text: string; open: boolean } {
	if (quiz.status === "GRADED")
		return {
			text: `Nilai ${quiz.score ?? 0}. ${(quiz.score ?? 0) >= quiz.kktp ? "Tuntas" : `Belum tuntas (batas ${quiz.kktp})`}`,
			open: false,
		};
	if (quiz.status === "SUBMITTED")
		return { text: "Menunggu nilai dari guru", open: false };
	if (quiz.ends_at && Date.parse(quiz.ends_at) < now)
		return { text: `Ditutup ${dateTimeShortId(quiz.ends_at)}`, open: false };
	if (quiz.status === "IN_PROGRESS")
		return { text: "Sedang dikerjakan", open: true };
	if (quiz.starts_at && Date.parse(quiz.starts_at) > now)
		return { text: `Dibuka ${dateTimeShortId(quiz.starts_at)}`, open: false };
	return {
		text: quiz.ends_at
			? `Bisa dikerjakan sampai ${dateTimeShortId(quiz.ends_at)}`
			: "Bisa dikerjakan",
		open: true,
	};
}
