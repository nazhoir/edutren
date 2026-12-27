// Points a teacher gives to the answers of one student.
export interface SheetItem {
	question_id: string;
	question_type: string;
	prompt: string;
	options: unknown;
	answer_key: unknown;
	answer: unknown;
	is_correct: boolean | null;
	manual_score: number | null;
}

export const needsPoints = (item: SheetItem): boolean =>
	item.answer !== null &&
	item.is_correct === null &&
	item.manual_score === null;

/** What was typed since the last save; an emptied field takes the points back. */
export function changedPoints(
	items: SheetItem[],
	typed: Record<string, string>,
):
	| { scores: { question_id: string; score: number | null }[] }
	| { error: string } {
	const scores: { question_id: string; score: number | null }[] = [];
	for (const [index, item] of items.entries()) {
		const text = (typed[item.question_id] ?? "").trim().replace(",", ".");
		const score = text === "" ? null : Number(text);
		if (score !== null && !(score >= 0 && score <= 100))
			return { error: `Poin soal ${index + 1} harus 0 sampai 100.` };
		if (score !== item.manual_score)
			scores.push({ question_id: item.question_id, score });
	}
	return { scores };
}
