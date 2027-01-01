// The exam of a student: what the server sends, and the small rules of the exam room.
import { LETTERS } from "../question";

export type ExamState =
	| "RUNNING"
	| "READY"
	| "WAITING_OPEN"
	| "UPCOMING"
	| "WAITING_GRADE"
	| "GRADED"
	| "MISSED";

export interface MyExam {
	session_id: string;
	title: string;
	subject: string;
	room: string | null;
	starts_at: string;
	ends_at: string;
	duration_minutes: number;
	question_count: number;
	submitted_at: string | null;
	score: number | null;
	/** False for a quiz of an online class: no proctor reads a token out. */
	needs_token: boolean;
	state: ExamState;
}

export interface Question {
	id: string;
	question_type: string;
	prompt: string;
	options: unknown;
	media_key: string | null;
}

export interface Room {
	attempt_id: string;
	title: string;
	subject: string;
	deadline_at: string;
	now: string;
	answers: Record<string, unknown>;
}

const GROUPS: { title: string; states: ExamState[] }[] = [
	{
		title: "Hari ini dan sedang berjalan",
		states: ["RUNNING", "READY", "WAITING_OPEN"],
	},
	{ title: "Akan datang", states: ["UPCOMING"] },
	{ title: "Sudah lewat", states: ["WAITING_GRADE", "GRADED", "MISSED"] },
];

/** The exams per part of the page; what comes next is first in line. */
export function groupExams(
	exams: MyExam[],
): { title: string; exams: MyExam[] }[] {
	return GROUPS.map(({ title, states }) => {
		const inGroup = exams.filter((exam) => states.includes(exam.state));
		return {
			title,
			// The server sends the latest first; that only suits what is over.
			exams: states.includes("GRADED") ? inGroup : inGroup.reverse(),
		};
	}).filter((group) => group.exams.length > 0);
}

/** Whether a value counts as an answer; the server uses the same rule. */
export function answered(value: unknown): boolean {
	if (value === null || value === undefined) return false;
	if (typeof value === "string") return value.trim() !== "";
	if (Array.isArray(value)) return value.some(answered);
	if (typeof value === "object") return Object.values(value).some(answered);
	return true;
}

/** `1:05:09` or `05:09`; never below zero. */
export function clock(ms: number): string {
	const total = Math.max(0, Math.ceil(ms / 1000));
	const pad = (n: number) => String(n).padStart(2, "0");
	const [h, m, s] = [
		Math.floor(total / 3600),
		Math.floor((total % 3600) / 60),
		total % 60,
	];
	return h > 0 ? `${h}:${pad(m)}:${pad(s)}` : `${pad(m)}:${pad(s)}`;
}

/** Said once by a screen reader when this much time is left. */
export function timeWarning(ms: number): string {
	if (ms <= 0) return "Waktu habis.";
	if (ms <= 60_000) return "Sisa waktu satu menit.";
	if (ms <= 300_000) return "Sisa waktu lima menit.";
	return "";
}

const list = (value: unknown): string[] =>
	Array.isArray(value) ? value.map(String) : [];

export const letterOf = (index: number): string =>
	LETTERS[index] ?? String.fromCharCode(65 + index);

export const choicesOf = (options: unknown): string[] => list(options);

export function pairsOf(options: unknown): { left: string[]; right: string[] } {
	const { left, right } = (options ?? {}) as Record<string, unknown>;
	return { left: list(left), right: list(right) };
}

/** The new answer after a choice is ticked or not; kept in the order of the letters. */
export function toggleChoice(
	value: unknown,
	letter: string,
	on: boolean,
): string[] {
	const others = list(value).filter((item) => item !== letter);
	return (on ? [...others, letter] : others).sort();
}

/** An answer (or a key) as lines a teacher can read. */
export function answerLines(
	type: string,
	options: unknown,
	answer: unknown,
): string[] {
	if (!answered(answer)) return [];
	if (type === "SINGLE_CHOICE" || type === "MULTIPLE_CHOICE") {
		const choices = choicesOf(options);
		return (Array.isArray(answer) ? answer : [answer]).map((item) => {
			const letter = String(item).trim().toUpperCase();
			const text = choices[letter.charCodeAt(0) - 65];
			return text ? `${letter}. ${text}` : letter;
		});
	}
	if (type === "MATCHING") {
		const { left, right } = pairsOf(options);
		const pairs = answer as Record<string, unknown>;
		return left.map((statement, index) => {
			const letter = String(pairs[String(index + 1)] ?? "")
				.trim()
				.toUpperCase();
			const match = letter ? right[letter.charCodeAt(0) - 65] : undefined;
			return `${statement}: ${match ?? (letter || "tidak dijawab")}`;
		});
	}
	return Array.isArray(answer) ? answer.map(String) : [String(answer)];
}
