// Shapes and small rules of grading one class. Letters follow the scale the server sends.
export interface GradeStep {
	min: number;
	letter: string;
	point: number;
}

export interface ClassGrade {
	krs_item_id: string;
	full_name: string;
	nis: string | null;
	numeric_score: number | null;
	/** `DRAFT` or `FINAL`; empty while there is no score. */
	status: string | null;
}

export interface ClassGrades {
	title: string;
	scale: GradeStep[];
	students: ClassGrade[];
}

/** The typed score per student, as text so a half-typed number is not lost. */
export type Typed = Record<string, string>;

export const typedOf = ({ students }: ClassGrades): Typed =>
	Object.fromEntries(
		students.map((one) => [
			one.krs_item_id,
			one.numeric_score === null
				? ""
				: String(one.numeric_score).replace(".", ","),
		]),
	);

/** The number in the field; `null` when empty, `undefined` when it is no score of 0 to 100. */
export function scoreOf(text = ""): number | null | undefined {
	const clean = text.trim().replace(",", ".");
	if (!clean) return null;
	if (!/^\d{1,3}(\.\d{1,2})?$/.test(clean)) return undefined;
	const score = Number(clean);
	return score <= 100 ? score : undefined;
}

export function letterOf(scale: GradeStep[], text: string): string {
	const score = scoreOf(text);
	return typeof score === "number"
		? (scale.find(({ min }) => score >= min)?.letter ?? "")
		: "";
}

/** What to send: only the scores that differ from what is stored. */
export function changesOf(
	{ students }: ClassGrades,
	typed: Typed,
): { krs_item_id: string; numeric_score: number | null }[] {
	return students.flatMap((one) => {
		const score = scoreOf(typed[one.krs_item_id]);
		return score === undefined || score === one.numeric_score
			? []
			: [{ krs_item_id: one.krs_item_id, numeric_score: score }];
	});
}
