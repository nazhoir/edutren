import { describe, expect, test } from "bun:test";
import {
	answered,
	answerLines,
	clock,
	groupExams,
	type MyExam,
	timeWarning,
	toggleChoice,
} from "./exam";

const exam = (title: string, state: MyExam["state"]): MyExam => ({
	session_id: title,
	title,
	subject: "IPA",
	room: null,
	starts_at: "2026-01-01T00:00:00Z",
	ends_at: "2026-01-01T02:00:00Z",
	duration_minutes: 60,
	question_count: 2,
	submitted_at: null,
	score: null,
	state,
});

describe("ujian siswa", () => {
	test("yang paling dekat tampil lebih dulu", () => {
		const groups = groupExams([
			exam("minggu depan", "UPCOMING"),
			exam("besok", "UPCOMING"),
			exam("sekarang", "READY"),
			exam("kemarin", "GRADED"),
			exam("dulu", "MISSED"),
		]);
		expect(groups.map((g) => g.exams.map((e) => e.title))).toEqual([
			["sekarang"],
			["besok", "minggu depan"],
			["kemarin", "dulu"],
		]);
		expect(groupExams([])).toEqual([]);
	});

	test("jawaban kosong dalam semua bentuk tidak dihitung terjawab", () => {
		for (const blank of [null, undefined, " ", [], {}, { "1": "" }])
			expect(answered(blank)).toBe(false);
		for (const filled of ["A", ["A"], { "1": "B", "2": "" }])
			expect(answered(filled)).toBe(true);
	});

	test("sisa waktu", () => {
		expect(clock(3_909_000)).toBe("1:05:09");
		expect(clock(59_001)).toBe("01:00");
		expect(clock(-5)).toBe("00:00");
		expect(timeWarning(400_000)).toBe("");
		expect(timeWarning(299_000)).toContain("lima");
		expect(timeWarning(1_000)).toContain("satu");
	});

	test("pilihan ganda kompleks tetap urut", () => {
		expect(toggleChoice(["C"], "A", true)).toEqual(["A", "C"]);
		expect(toggleChoice(["A", "C"], "A", false)).toEqual(["C"]);
		expect(toggleChoice(undefined, "B", true)).toEqual(["B"]);
	});

	test("jawaban ditulis sebagai kalimat, bukan kode", () => {
		const options = ["Satu", "Dua"];
		expect(answerLines("SINGLE_CHOICE", options, "B")).toEqual(["B. Dua"]);
		expect(answerLines("MULTIPLE_CHOICE", options, ["A", "B"])).toEqual([
			"A. Satu",
			"B. Dua",
		]);
		expect(
			answerLines(
				"MATCHING",
				{ left: ["Jabar", "Jatim"], right: ["Bandung", "Surabaya"] },
				{ "1": "A" },
			),
		).toEqual(["Jabar: Bandung", "Jatim: tidak dijawab"]);
		expect(answerLines("ESSAY", [], "Karena air.")).toEqual(["Karena air."]);
		expect(answerLines("ESSAY", [], null)).toEqual([]);
	});
});
