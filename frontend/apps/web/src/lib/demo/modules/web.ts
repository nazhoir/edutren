import type { ModuleUi } from "./types";

export const WEB_MODULES: ModuleUi[] = [
	{
		code: "website",
		label: "Website",
		icon: "globe",
		description: "Website lembaga: halaman, blok konten, domain kustom, dan status SSL.",
		views: [
			{ key: "situs", table: "cms_websites", label: "Situs", singular: "Situs", icon: "globe", columns: ["name", "slug", "custom_domain", "ssl_status", "status"], search: ["name", "slug", "custom_domain"], filters: ["status", "ssl_status"], read: "CONTENT_PUBLISH", write: "CONTENT_PUBLISH", fields: { theme: { kind: "select", options: [{ value: "tenang", label: "Tenang (teal)" }, { value: "klasik", label: "Klasik" }, { value: "kontras", label: "Kontras tinggi" }] } }, children: [{ table: "cms_pages", fk: "website_id", label: "Halaman", columns: ["title", "slug", "status", "published_at"], create: true }] },
			{ key: "halaman", table: "cms_pages", label: "Halaman", singular: "Halaman", icon: "file", columns: ["title", "slug", "website_id", "published_at", "status"], search: ["title", "slug"], filters: ["status", "website_id"], read: "CONTENT_PUBLISH", write: "CONTENT_PUBLISH", detailPanel: "website/page-builder", fields: { seo: { kind: "json", label: "SEO (JSON)" } }, children: [{ table: "cms_page_blocks", fk: "page_id", label: "Blok", columns: ["position", "block_type"], create: true }] },
			{ key: "blok", table: "cms_page_blocks", label: "Blok", singular: "Blok", hidden: true, read: "CONTENT_PUBLISH", write: "CONTENT_PUBLISH", fields: { block_type: { kind: "select", options: ["hero", "text", "image", "stats", "posts", "cta", "gallery"].map((v) => ({ value: v, label: v })) }, content: { kind: "json" } } },
		],
	},
	{
		code: "blog",
		label: "Berita & Artikel",
		icon: "newspaper",
		description: "Berita sekolah dengan kategori, draf, terbit, dan arsip.",
		views: [
			{ key: "artikel", table: "cms_blog_posts", label: "Artikel", singular: "Artikel", icon: "newspaper", columns: ["title", "category_id", "published_at", "status"], search: ["title", "excerpt"], filters: ["status", "category_id"], sort: { field: "created_at", dir: "desc" }, form: [{ title: "Artikel", fields: ["website_id", "category_id", "title", "slug", "excerpt", "body"] }], fields: { body: { kind: "richtext", rows: 12 }, slug: { hint: "Terisi otomatis dari judul; huruf kecil dan tanda hubung." } }, read: "CONTENT_PUBLISH", write: "CONTENT_PUBLISH", deleteBlocked: (r) => (r.status !== "DRAFT" ? "Hanya draf yang dapat dihapus; arsipkan artikel terbit." : null), createLabel: "Tulis artikel" },
			{ key: "kategori", table: "cms_blog_categories", label: "Kategori", singular: "Kategori", icon: "tag", columns: ["name", "slug", "website_id"], read: "CONTENT_PUBLISH", write: "CONTENT_PUBLISH" },
		],
	},
	{
		code: "elearning",
		label: "E-Learning",
		icon: "monitor",
		description: "Kelas daring per rombel: materi, tugas, pengumpulan, kuis, dan pengumuman.",
		views: [
			{ key: "kelas", table: "lms_courses", label: "Kelas daring", singular: "Kelas", icon: "monitor", columns: ["title", "study_group_id", "subject", "status"], search: ["title", "subject"], filters: ["status", "study_group_id"], read: "ACADEMIC_READ", write: "ACADEMIC_WRITE", children: [
				{ table: "lms_lessons", fk: "course_id", label: "Materi", columns: ["position", "title", "published_at"], create: true },
				{ table: "lms_assignments", fk: "course_id", label: "Tugas", columns: ["title", "due_at", "max_score"], create: true },
				{ table: "lms_quizzes", fk: "course_id", label: "Kuis", columns: ["title", "quiz_type", "question_count", "kktp"], create: true },
				{ table: "lms_class_announcements", fk: "course_id", label: "Pengumuman", columns: ["created_at", "title"], create: true },
				{ table: "lms_enrollments", fk: "course_id", label: "Peserta", columns: ["student_id", "enrolled_on"] },
			] },
			{ key: "materi", table: "lms_lessons", label: "Materi", singular: "Materi", hidden: true, read: "ACADEMIC_READ", write: "ACADEMIC_WRITE", fields: { content: { kind: "richtext", rows: 10 } } },
			{ key: "tugas", table: "lms_assignments", label: "Tugas", singular: "Tugas", icon: "clipboard", columns: ["title", "course_id", "due_at", "max_score"], search: ["title"], filters: ["course_id"], read: "ACADEMIC_READ", write: "ACADEMIC_WRITE", children: [{ table: "lms_submissions", fk: "assignment_id", label: "Pengumpulan", columns: ["student_id", "submitted_at", "score", "status"] }] },
			{ key: "pengumpulan", table: "lms_submissions", label: "Pengumpulan tugas", singular: "Pengumpulan", icon: "inbox", columns: ["student_id", "assignment_id", "submitted_at", "score", "status"], filters: ["status"], readonly: true, read: "ACADEMIC_READ", write: "ACADEMIC_WRITE" },
			{ key: "kuis", table: "lms_quizzes", label: "Kuis", singular: "Kuis", hidden: true, read: "ACADEMIC_READ", write: "ACADEMIC_WRITE" },
			{ key: "pengumuman", table: "lms_class_announcements", label: "Pengumuman kelas", singular: "Pengumuman", hidden: true, read: "ACADEMIC_READ", write: "ACADEMIC_WRITE" },
			{ key: "peserta", table: "lms_enrollments", label: "Peserta kelas", singular: "Peserta", hidden: true, readonly: true, read: "ACADEMIC_READ" },
		],
	},
	{
		code: "cbt",
		label: "Ujian (CBT)",
		icon: "clipboard-check",
		description: "Bank soal 5 tipe, ujian bertoken, sesi per rombel, pengawasan langsung, anti-curang, dan berita acara.",
		views: [
			{ key: "bank-soal", table: "cbt_question_banks", label: "Bank soal", singular: "Bank soal", icon: "database", columns: ["name", "subject", "shared_with_foundation"], search: ["name", "subject"], read: "ACADEMIC_READ", write: "ACADEMIC_WRITE", children: [{ table: "cbt_questions", fk: "bank_id", label: "Soal", columns: ["question_type", "prompt", "answer_key"], create: true }], importable: true },
			{ key: "soal", table: "cbt_questions", label: "Soal", singular: "Soal", hidden: true, read: "ACADEMIC_READ", write: "ACADEMIC_WRITE", detailPanel: "cbt/question-preview", fields: { prompt: { kind: "textarea", rows: 4 }, options: { kind: "json", label: "Pilihan (JSON larik)" }, answer_key: { kind: "text", hint: "PG: huruf (A–E); PG kompleks: A,C; menjodohkan: 1-a,2-b; esai: kosong." }, media_key: { kind: "file", accept: "image/*,audio/*" } } },
			{ key: "ujian", table: "cbt_exams", label: "Ujian", singular: "Ujian", icon: "clipboard-check", columns: ["title", "starts_at", "duration_minutes", "mode", "token"], search: ["title"], filters: ["mode", "bank_id"], read: "ACADEMIC_READ", write: "ACADEMIC_WRITE", children: [{ table: "cbt_exam_sessions", fk: "exam_id", label: "Sesi", columns: ["study_group_id", "room", "mode", "status"], create: true }], fields: { token: { hint: "6 karakter; dibacakan pengawas saat sesi dibuka." } } },
			{ key: "sesi", table: "cbt_exam_sessions", label: "Sesi & pengawasan", singular: "Sesi", icon: "eye", columns: ["exam_id", "study_group_id", "room", "mode", "status"], filters: ["status", "mode"], read: "ACADEMIC_READ", write: "ACADEMIC_WRITE", detailPanel: "cbt/proctor", children: [{ table: "cbt_student_attempts", fk: "session_id", label: "Peserta", columns: ["student_id", "started_at", "submitted_at", "score", "status"] }, { table: "cbt_proctor_reports", fk: "session_id", label: "Berita acara", columns: ["created_at", "notes"], create: true }] },
			{ key: "percobaan", table: "cbt_student_attempts", label: "Hasil ujian", singular: "Percobaan", icon: "bar-chart", columns: ["student_id", "session_id", "submitted_at", "score", "status"], filters: ["status"], readonly: true, read: "ACADEMIC_READ", write: "ACADEMIC_WRITE", children: [{ table: "cbt_attempt_answers", fk: "attempt_id", label: "Jawaban", columns: ["question_id", "answer", "is_correct"] }, { table: "cbt_anti_cheat_events", fk: "attempt_id", label: "Kejadian anti-curang", columns: ["created_at", "event_type", "detail"] }] },
			{ key: "berita-acara", table: "cbt_proctor_reports", label: "Berita acara", singular: "Berita acara", hidden: true, read: "ACADEMIC_READ", write: "ACADEMIC_WRITE", fields: { signed_document_key: { kind: "file", accept: "application/pdf" } } },
		],
	},
	{
		code: "library",
		label: "Perpustakaan",
		icon: "library",
		description: "Katalog, eksemplar ber-barcode, sirkulasi pinjam/kembali dengan denda, dan e-book.",
		views: [
			{ key: "sirkulasi", table: "lib_circulations", label: "Sirkulasi", singular: "Peminjaman", icon: "repeat", custom: "library/circulation", read: "ACADEMIC_READ", write: "ACADEMIC_WRITE" },
			{ key: "peminjaman", table: "lib_circulations", label: "Riwayat peminjaman", singular: "Peminjaman", icon: "list", columns: ["copy_id", "student_id", "borrowed_on", "due_on", "returned_on", "fine_amount_minor", "status"], filters: ["status"], sort: { field: "borrowed_on", dir: "desc" }, readonly: true, read: "ACADEMIC_READ", write: "ACADEMIC_WRITE" },
			{ key: "katalog", table: "lib_catalog_books", label: "Katalog", singular: "Buku", icon: "book", columns: ["title", "author", "publisher", "published_year", "isbn", "ddc"], search: ["title", "author", "isbn"], read: "ACADEMIC_READ", write: "ACADEMIC_WRITE", importable: true, children: [{ table: "lib_book_copies", fk: "book_id", label: "Eksemplar", columns: ["barcode", "status"], create: true }, { table: "lib_ebooks", fk: "book_id", label: "E-book", columns: ["title", "format"], create: true }] },
			{ key: "eksemplar", table: "lib_book_copies", label: "Eksemplar", singular: "Eksemplar", icon: "barcode", columns: ["barcode", "book_id", "status"], search: ["barcode"], filters: ["status"], read: "ACADEMIC_READ", write: "ACADEMIC_WRITE" },
			{ key: "ebook", table: "lib_ebooks", label: "E-book", singular: "E-book", icon: "tablet", columns: ["title", "format", "file_key"], search: ["title"], filters: ["format"], read: "ACADEMIC_READ", write: "ACADEMIC_WRITE", fields: { file_key: { kind: "file", accept: ".pdf,.epub", label: "Berkas e-book" } }, children: [{ table: "lib_ebook_read_logs", fk: "ebook_id", label: "Log baca", columns: ["student_id", "read_at"] }] },
		],
	},
];
