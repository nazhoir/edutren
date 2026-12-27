// Answers of one exam question: what the author fills in, and what the server grades.
export const LETTERS = ["A", "B", "C", "D", "E"] as const;

export interface AnswerDraft {
	/** Choices A to E. */
	options: string[];
	/** Positions of the right choices. */
	correct: number[];
	/** Short answer: one accepted answer per line. */
	accepted: string;
	/** Matching: a statement and the item that belongs to it. */
	matches: { left: string; right: string }[];
}

export const emptyAnswers = (): AnswerDraft => ({
	options: ["", "", "", ""],
	correct: [],
	accepted: "",
	matches: [
		{ left: "", right: "" },
		{ left: "", right: "" },
		{ left: "", right: "" },
	],
});

const list = (value: unknown): unknown[] => (Array.isArray(value) ? value : []);
const text = (value: unknown): string =>
	typeof value === "string" || typeof value === "number" ? String(value) : "";
/** Position of a letter key such as "B"; -1 when it is not a letter. */
const position = (letter: unknown): number =>
	/^[a-z]$/i.test(text(letter).trim())
		? text(letter).trim().toUpperCase().charCodeAt(0) - 65
		: -1;

/** The stored question as the author filled it in: the reverse of `answersFor`. */
export function draftOf(question: Record<string, unknown>): AnswerDraft {
	const empty = emptyAnswers();
	const key = (question.answer_key as { correct?: unknown } | null)?.correct;
	switch (question.question_type) {
		case "SHORT_ANSWER":
			return {
				...empty,
				accepted: (Array.isArray(key) ? key : [key])
					.map(text)
					.filter(Boolean)
					.join("\n"),
			};
		case "MATCHING": {
			const { left, right } = (question.options ?? {}) as Record<
				string,
				unknown
			>;
			const pairs = (key ?? {}) as Record<string, unknown>;
			const matches = list(left).map((item, index) => ({
				left: text(item),
				right: text(list(right)[position(pairs[String(index + 1)])]),
			}));
			return matches.length ? { ...empty, matches } : empty;
		}
		case "SINGLE_CHOICE":
		case "MULTIPLE_CHOICE": {
			const options = list(question.options).map(text);
			return {
				...empty,
				options: options.length ? options : empty.options,
				correct: (Array.isArray(key) ? key : [key])
					.map(position)
					.filter((index) => index >= 0 && index < options.length),
			};
		}
		default:
			return empty;
	}
}

export type AnswerResult =
	{ options: unknown; answer_key: Record<string, unknown> } | { error: string };

/** Turns the draft into the stored shape, or says what is still missing. */
export function answersFor(type: string, draft: AnswerDraft): AnswerResult {
	if (type === "ESSAY") return { options: [], answer_key: {} };
	if (type === "SHORT_ANSWER") {
		const accepted = draft.accepted
			.split("\n")
			.map((line) => line.trim())
			.filter(Boolean);
		return accepted.length
			? { options: [], answer_key: { correct: accepted } }
			: { error: "Isi minimal satu jawaban yang diterima." };
	}
	if (type === "MATCHING") {
		const matches = draft.matches
			.map(({ left, right }) => ({ left: left.trim(), right: right.trim() }))
			.filter(({ left, right }) => left || right);
		if (matches.some(({ left, right }) => !left || !right))
			return { error: "Setiap pernyataan harus punya pasangan." };
		if (matches.length < 2) return { error: "Isi minimal dua pasangan." };
		// Alphabetical order, so the position of an item never gives its pair away.
		const right = [...new Set(matches.map((m) => m.right))].sort((a, b) =>
			a.localeCompare(b, "id"),
		);
		return {
			options: { left: matches.map((m) => m.left), right },
			answer_key: {
				correct: Object.fromEntries(
					matches.map((m, index) => [
						String(index + 1),
						String.fromCharCode(65 + right.indexOf(m.right)),
					]),
				),
			},
		};
	}
	const last = draft.options.findLastIndex((option) => option.trim());
	const options = draft.options.slice(0, last + 1).map((o) => o.trim());
	if (options.length < 2) return { error: "Isi minimal dua pilihan jawaban." };
	const gap = options.findIndex((option) => !option);
	if (gap >= 0) return { error: `Pilihan ${LETTERS[gap]} masih kosong.` };
	// After a change from several answers to one, only the last mark still counts.
	const single = type === "SINGLE_CHOICE";
	const correct = (single ? draft.correct.slice(-1) : draft.correct)
		.filter((index) => index < options.length)
		.sort((a, b) => a - b)
		.map((index) => LETTERS[index] as string);
	if (!correct.length) return { error: "Tandai jawaban yang benar." };
	return {
		options,
		answer_key: { correct: single ? correct[0] : correct },
	};
}
