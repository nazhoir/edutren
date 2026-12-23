import { expect, test } from "bun:test";
import { changedPoints, needsPoints, type SheetItem } from "./grading";

const item = (id: string, more: Partial<SheetItem> = {}): SheetItem => ({
	question_id: id,
	question_type: "ESSAY",
	prompt: "Jelaskan",
	options: [],
	answer_key: {},
	answer: "Karena air",
	is_correct: null,
	manual_score: null,
	...more,
});

test("hanya poin yang berubah yang dikirim", () => {
	const items = [item("a"), item("b", { manual_score: 70 }), item("c")];
	expect(changedPoints(items, { a: "82,5", b: "70", c: "" })).toEqual({
		scores: [{ question_id: "a", score: 82.5 }],
	});
	expect(changedPoints(items, { b: "" })).toEqual({
		scores: [{ question_id: "b", score: null }],
	});
	expect(changedPoints(items, { b: "70", c: "101" })).toEqual({
		error: "Poin soal 3 harus 0 sampai 100.",
	});
	expect(changedPoints(items, { a: "x", b: "70" })).toHaveProperty("error");
});

test("yang menunggu guru", () => {
	expect(needsPoints(item("a"))).toBe(true);
	expect(needsPoints(item("a", { answer: null, is_correct: false }))).toBe(
		false,
	);
	expect(needsPoints(item("a", { manual_score: 0 }))).toBe(false);
});
