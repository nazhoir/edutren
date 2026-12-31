import { describe, expect, test } from "bun:test";
import { type Quiz, quizState, type Task, taskState, webLink } from "./classroom";

const NOW = Date.parse("2026-12-31T10:00:00Z");
const task = (over: Partial<Task>): Task => ({
	id: "t",
	title: "Tugas",
	instructions: null,
	due_at: null,
	max_score: 100,
	submitted_at: null,
	status: null,
	answer_text: null,
	file_key: null,
	score: null,
	feedback: null,
	...over,
});
const quiz = (over: Partial<Quiz>): Quiz => ({
	id: "q",
	title: "Kuis",
	quiz_type: "QUIZ",
	kktp: 75,
	question_count: 5,
	starts_at: "2026-12-31T08:00:00Z",
	ends_at: "2026-12-31T12:00:00Z",
	duration_minutes: 30,
	session_id: "s",
	status: null,
	score: null,
	...over,
});

describe("tugas siswa", () => {
	test("masih bisa dikumpulkan sampai dinilai, juga setelah batas waktu", () => {
		expect(taskState(task({}), NOW)).toEqual({
			text: "Belum dikumpulkan",
			open: true,
			late: false,
		});
		expect(taskState(task({ due_at: "2026-12-30T10:00:00Z" }), NOW)).toMatchObject({
			open: true,
			late: true,
		});
		expect(taskState(task({ status: "GRADED", score: 90 }), NOW).open).toBe(false);
	});
});

describe("kuis siswa", () => {
	test("hanya terbuka dalam waktunya", () => {
		expect(quizState(quiz({}), NOW).open).toBe(true);
		expect(quizState(quiz({ starts_at: "2026-12-31T11:00:00Z" }), NOW).open).toBe(false);
		expect(quizState(quiz({ ends_at: "2026-12-31T09:00:00Z" }), NOW).open).toBe(false);
		expect(quizState(quiz({ status: "IN_PROGRESS" }), NOW).open).toBe(true);
	});

	test("hasil dibandingkan dengan batas tuntas", () => {
		expect(quizState(quiz({ status: "GRADED", score: 80 }), NOW).text).toContain("Tuntas");
		expect(quizState(quiz({ status: "GRADED", score: 60 }), NOW).text).toContain("Belum tuntas");
	});
});

test("hanya alamat web yang menjadi tautan", () => {
	expect(webLink("https://contoh.sch.id/video")).toBe("https://contoh.sch.id/video");
	expect(webLink("javascript:alert(1)")).toBeNull();
	expect(webLink("buku halaman 10")).toBeNull();
});
