import type { ModuleUi } from "../types";

export const cbt: ModuleUi = {
	code: "cbt",
	label: "Ujian CBT",
	icon: "clipboard-check",
	description:
		"Bank soal 5 tipe, ujian bertoken, sesi per rombel, pengawasan langsung, anti-curang, dan berita acara.",
	views: [
		{
			key: "bank-soal",
			table: "cbt_question_banks",
			label: "Bank soal",
			singular: "Bank soal",
			icon: "database",
			columns: ["name", "subject", "shared_with_foundation"],
			search: ["name", "subject"],
			read: "ACADEMIC_READ",
			write: "TEACHING_WRITE",
			children: [
				{
					table: "cbt_questions",
					fk: "bank_id",
					label: "Soal",
					columns: ["question_type", "prompt", "answer_key"],
					rowActions: true,
				},
			],
			fields: {
				shared_with_foundation: {
					label: "Bagikan ke lembaga lain",
					hint: "Lembaga lain di yayasan yang sama bisa menyalin bank ini beserta kuncinya.",
				},
			},
		},
		{
			key: "bank-bersama",
			table: "cbt_question_banks",
			label: "Bank dari lembaga lain",
			singular: "Bank bersama",
			icon: "share",
			custom: "cbt/shared-banks",
			read: "TEACHING_WRITE",
		},
		{
			key: "soal",
			table: "cbt_questions",
			label: "Soal",
			singular: "Soal",
			hidden: true,
			read: "TEACHING_READ",
			write: "TEACHING_WRITE",
			detailPanel: "cbt/question-preview",
			fields: {
				prompt: { kind: "textarea", rows: 4 },
				// Written through "Tambah soal" on the bank, which knows the question type.
				options: { hidden: true },
				answer_key: { hidden: true },
				media_key: { kind: "file", accept: "image/*,audio/mpeg" },
			},
		},
		{
			key: "ujian",
			table: "cbt_exams",
			label: "Ujian",
			singular: "Ujian",
			icon: "clipboard-check",
			columns: ["title", "starts_at", "duration_minutes", "token"],
			search: ["title"],
			filters: ["bank_id"],
			read: "ACADEMIC_READ",
			write: "ACADEMIC_WRITE",
			children: [
				{
					table: "cbt_exam_sessions",
					fk: "exam_id",
					label: "Sesi",
					columns: ["study_group_id", "room", "status"],
				},
			],
			fields: {
				// Every exam runs online; nothing to choose.
				mode: { hidden: true },
				token: { hint: "6 karakter; dibacakan pengawas saat sesi dibuka." },
			},
		},
		{
			key: "sesi",
			table: "cbt_exam_sessions",
			label: "Sesi & pengawasan",
			singular: "Sesi",
			icon: "eye",
			columns: ["exam_id", "study_group_id", "room", "status"],
			filters: ["status"],
			read: "ACADEMIC_READ",
			write: "ACADEMIC_WRITE",
			children: [
				{
					table: "cbt_student_attempts",
					fk: "session_id",
					label: "Peserta",
					columns: [
						"student_id",
						"started_at",
						"submitted_at",
						"score",
						"status",
					],
				},
				{
					table: "cbt_proctor_reports",
					fk: "session_id",
					label: "Berita acara",
					columns: ["created_at", "notes"],
				},
			],
		},
		{
			key: "percobaan",
			table: "cbt_student_attempts",
			label: "Hasil ujian",
			singular: "Percobaan",
			icon: "bar-chart",
			columns: ["student_id", "session_id", "submitted_at", "score", "status"],
			filters: ["status"],
			fields: {
				status: {
					options: [
						{ value: "IN_PROGRESS", label: "Sedang dikerjakan" },
						{ value: "SUBMITTED", label: "Menunggu nilai guru" },
						{ value: "GRADED", label: "Sudah dinilai" },
					],
				},
			},
			readonly: true,
			detailPanel: "cbt/attempt-grading",
			read: "TEACHING_READ",
			write: "TEACHING_WRITE",
			children: [
				{
					table: "cbt_anti_cheat_events",
					fk: "attempt_id",
					label: "Kejadian anti-curang",
					columns: ["created_at", "event_type", "detail"],
				},
			],
		},
		{
			key: "berita-acara",
			table: "cbt_proctor_reports",
			label: "Berita acara",
			singular: "Berita acara",
			hidden: true,
			read: "ACADEMIC_READ",
			write: "ACADEMIC_WRITE",
			fields: {
				signed_document_key: { kind: "file", accept: "application/pdf" },
			},
		},
	],
};
