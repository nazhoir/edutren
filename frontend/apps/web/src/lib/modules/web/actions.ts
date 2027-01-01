// Row actions for the tables of the web modules. `app/actions.ts` decides which ones show.
import {
	questionBody,
	questionFields,
	statusFieldOf,
	today,
} from "../../app/actionFields";
import type { RowAction } from "../../app/actions";

export const WEB_ACTIONS: Record<string, RowAction[]> = {
	lib_catalog_books: [
		{
			table: "lib_catalog_books",
			key: "copies",
			label: "Tambah eksemplar",
			statusAction: false,
			tone: "neutral",
			statusColumn: "status",
			request: { method: "post", path: "/api/v1/library/books/{id}/copies" },
			fields: [
				{
					name: "barcode",
					label: "Kode batang",
					kind: "text",
					required: false,
					placeholder: "Otomatis",
					hint: "Pindai atau ketik nomor yang tertempel di buku. Kosongkan bila belum ada; nomor berikutnya dipakai.",
				},
			],
		},
	],
	lms_quizzes: [
		{
			table: "lms_quizzes",
			key: "results",
			label: "Hasil kuis",
			statusAction: false,
			tone: "neutral",
			statusColumn: "status",
			hideWhen: (row) => !row.cbt_session_id,
			request: {
				method: "get",
				path: "/api/v1/elearning/quizzes/{id}/results",
			},
			dialog: () => import("./screens/QuizResults.svelte"),
			fields: [],
		},
		{
			table: "lms_quizzes",
			key: "delete",
			label: "Hapus kuis",
			statusAction: false,
			tone: "danger",
			statusColumn: "status",
			hideWhen: (row) => !row.cbt_session_id,
			confirm:
				"Kuis hilang dari kelas siswa. Kuis yang sudah dikerjakan tidak bisa dihapus.",
			successMessage: "Kuis dihapus.",
			request: { method: "delete", path: "/api/v1/elearning/quizzes/{id}" },
			fields: [],
		},
	],
	lms_submissions: [
		{
			table: "lms_submissions",
			key: "grade",
			label: "Beri nilai",
			statusAction: true,
			from: ["SUBMITTED", "LATE", "GRADED"],
			tone: "primary",
			statusColumn: "status",
			permission: "TEACHING_WRITE",
			request: {
				method: "patch",
				path: "/api/v1/elearning/submissions/{id}/grade",
			},
			dialog: () => import("./screens/GradeSubmission.svelte"),
			fields: [
				{
					name: "score",
					label: "Nilai",
					kind: "decimal",
					required: true,
					initial: (row) => row.score,
				},
				{
					name: "feedback",
					label: "Catatan untuk siswa",
					kind: "textarea",
					required: false,
					initial: (row) => row.feedback ?? "",
				},
			],
		},
	],
	cbt_exams: [
		{
			table: "cbt_exams",
			key: "sessions",
			label: "Tambah sesi ujian",
			statusAction: false,
			tone: "neutral",
			statusColumn: "status",
			fields: [
				{
					name: "study_group_id",
					label: "Rombel",
					kind: "entity",
					ref: "edu_study_groups",
					required: true,
				},
				{
					name: "room",
					label: "Ruangan",
					kind: "text",
					required: false,
					placeholder: "Contoh: Lab Komputer 1",
				},
			],
		},
	],
	cbt_question_banks: [
		{
			table: "cbt_question_banks",
			key: "questions",
			label: "Tambah soal",
			statusAction: false,
			tone: "neutral",
			statusColumn: "status",
			permission: "TEACHING_WRITE",
			fields: questionFields(),
			toBody: questionBody,
		},
	],
	cbt_exam_sessions: [
		{
			table: "cbt_exam_sessions",
			key: "status",
			label: "Ubah status sesi",
			statusAction: true,
			tone: "primary",
			statusColumn: "status",
			fields: [
				statusFieldOf("status", "Status", ["SCHEDULED", "OPEN", "CLOSED"]),
			],
		},
		{
			table: "cbt_exam_sessions",
			key: "proctor-report",
			label: "Buat berita acara",
			statusAction: false,
			tone: "neutral",
			statusColumn: "status",
			request: {
				method: "post",
				path: "/api/v1/cbt/sessions/{id}/proctor-report",
			},
			fields: [
				{
					name: "notes",
					label: "Catatan pengawas",
					kind: "textarea",
					required: true,
				},
				{
					name: "signed_document_key",
					label: "Berita acara bertanda tangan",
					kind: "file",
					accept: ".pdf,image/*",
					required: false,
				},
			],
		},
	],
	cms_websites: [
		{
			table: "cms_websites",
			key: "status",
			label: "Terbitkan situs",
			statusAction: true,
			tone: "primary",
			from: ["DRAFT"],
			confirm: "Situs tayang memakai halaman yang sudah dipublikasikan.",
			statusColumn: "status",
			fields: [
				statusFieldOf("status", "Status", ["LIVE"], (row) =>
					row.status === "DRAFT" ? "LIVE" : row.status,
				),
			],
		},
		{
			table: "cms_websites",
			key: "domain",
			label: "Atur domain",
			statusAction: false,
			tone: "neutral",
			statusColumn: "status",
			fields: [
				{
					name: "custom_domain",
					label: "Domain",
					kind: "text",
					required: true,
					placeholder: "sekolah.sch.id",
				},
			],
		},
	],
	cms_blog_posts: [
		{
			table: "cms_blog_posts",
			key: "status",
			label: "Ubah status artikel",
			statusAction: true,
			tone: "primary",
			statusColumn: "status",
			fields: [
				statusFieldOf("status", "Status", ["DRAFT", "PUBLISHED", "ARCHIVED"]),
			],
		},
	],
	cbt_questions: [
		{
			table: "cbt_questions",
			key: "edit",
			label: "Ubah soal",
			statusAction: false,
			tone: "neutral",
			statusColumn: "status",
			permission: "TEACHING_WRITE",
			request: { method: "patch", path: "/api/v1/cbt/questions/{id}" },
			fields: questionFields(true),
			toBody: questionBody,
		},
		{
			table: "cbt_questions",
			key: "delete",
			label: "Hapus soal",
			statusAction: false,
			tone: "danger",
			confirm:
				"Soal dihapus dari bank soal ini. Soal yang sudah dijawab siswa tidak bisa dihapus.",
			statusColumn: "status",
			permission: "TEACHING_WRITE",
			request: { method: "delete", path: "/api/v1/cbt/questions/{id}" },
			fields: [],
		},
	],
	lib_circulations: [
		{
			table: "lib_circulations",
			key: "return",
			label: "Kembalikan buku",
			statusAction: true,
			tone: "primary",
			from: ["LOANED"],
			statusColumn: "status",
			fields: [
				{
					name: "returned_on",
					label: "Tanggal kembali",
					kind: "date",
					required: false,
					initial: today,
				},
				{
					name: "fine_amount_minor",
					label: "Denda",
					kind: "money",
					required: false,
				},
			],
		},
	],
	lib_ebooks: [
		{
			table: "lib_ebooks",
			key: "read",
			label: "Tandai dibaca",
			statusAction: false,
			tone: "neutral",
			confirm:
				"Hanya akun peserta didik pemilik data yang dapat mencatat riwayat baca e-book ini.",
			statusColumn: "status",
			fields: [
				{
					name: "student_id",
					label: "Peserta didik",
					kind: "entity",
					ref: "mod_students",
					required: true,
					hint: "Pilih peserta didik yang sesuai dengan akun login saat ini.",
				},
			],
		},
	],
	lms_courses: [
		{
			table: "lms_courses",
			key: "enroll",
			label: "Daftarkan siswa",
			statusAction: false,
			tone: "primary",
			statusColumn: "status",
			fields: [
				{
					name: "student_id",
					label: "Siswa",
					kind: "person",
					ref: "mod_students",
					required: true,
				},
			],
		},
	],
};
