import { describe, expect, test } from "bun:test";
import {
	type AnswerDraft,
	answersFor,
	draftOf,
	emptyAnswers,
} from "./question";

const draft = (over: Partial<AnswerDraft>): AnswerDraft => ({
	...emptyAnswers(),
	...over,
});

describe("jawaban soal", () => {
	test("pilihan ganda menyimpan huruf jawaban", () => {
		const choices = { options: ["satu ", "dua", "", ""], correct: [1] };
		expect(answersFor("SINGLE_CHOICE", draft(choices))).toEqual({
			options: ["satu", "dua"],
			answer_key: { correct: "B" },
		});
		expect(
			answersFor("MULTIPLE_CHOICE", draft({ ...choices, correct: [1, 0] })),
		).toEqual({
			options: ["satu", "dua"],
			answer_key: { correct: ["A", "B"] },
		});
	});
	test("pilihan kosong dan kunci yang belum ditandai dijelaskan", () => {
		const error = (over: Partial<AnswerDraft>) =>
			answersFor("SINGLE_CHOICE", draft(over));
		expect(error({})).toEqual({ error: "Isi minimal dua pilihan jawaban." });
		expect(error({ options: ["a", "", "c"], correct: [0] })).toEqual({
			error: "Pilihan B masih kosong.",
		});
		expect(error({ options: ["a", "b"], correct: [3] })).toEqual({
			error: "Tandai jawaban yang benar.",
		});
	});
	test("menjodohkan mengacak urutan pasangan dan mencatat hurufnya", () => {
		const matches = [
			{ left: "Jepang", right: "Tokyo" },
			{ left: "Mesir", right: "Kairo" },
			{ left: "", right: "" },
		];
		expect(answersFor("MATCHING", draft({ matches }))).toEqual({
			options: { left: ["Jepang", "Mesir"], right: ["Kairo", "Tokyo"] },
			answer_key: { correct: { 1: "B", 2: "A" } },
		});
		expect(
			answersFor(
				"MATCHING",
				draft({ matches: [{ left: "Jepang", right: "" }] }),
			),
		).toEqual({ error: "Setiap pernyataan harus punya pasangan." });
	});
	test("isian singkat dan esai", () => {
		expect(
			answersFor(
				"SHORT_ANSWER",
				draft({ accepted: "Soekarno\n\nBung Karno " }),
			),
		).toEqual({
			options: [],
			answer_key: { correct: ["Soekarno", "Bung Karno"] },
		});
		expect(answersFor("SHORT_ANSWER", draft({}))).toHaveProperty("error");
		expect(answersFor("ESSAY", draft({}))).toEqual({
			options: [],
			answer_key: {},
		});
	});
	test("soal tersimpan terbuka lagi persis seperti saat diisi", () => {
		const drafts: [string, AnswerDraft][] = [
			["SINGLE_CHOICE", draft({ options: ["3", "4"], correct: [1] })],
			["MULTIPLE_CHOICE", draft({ options: ["a", "b", "c"], correct: [0, 2] })],
			["SHORT_ANSWER", draft({ accepted: "Soekarno\nBung Karno" })],
			[
				"MATCHING",
				draft({
					matches: [
						{ left: "Jepang", right: "Tokyo" },
						{ left: "Mesir", right: "Kairo" },
					],
				}),
			],
			["ESSAY", draft({})],
		];
		for (const [question_type, original] of drafts) {
			const stored = answersFor(question_type, original);
			expect(draftOf({ question_type, ...stored })).toEqual(original);
		}
	});
	test("kunci yang bentuknya tidak dikenal tidak merusak editor", () => {
		expect(
			draftOf({
				question_type: "SINGLE_CHOICE",
				options: null,
				answer_key: null,
			}),
		).toEqual(emptyAnswers());
		expect(
			draftOf({
				question_type: "SINGLE_CHOICE",
				options: ["a", "b"],
				answer_key: { correct: "Z" },
			}).correct,
		).toEqual([]);
	});
});
