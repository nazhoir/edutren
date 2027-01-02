// Which data can be imported from a spreadsheet, and what is special about each table.
//
// Columns, labels, choices, and required marks come from the same configuration as the add
// form (`form.ts`); a table is listed here only when adding many rows at once makes sense.
// Money movements, approvals, signatures, and tables that need an uploaded file stay out.

import type { ImportColumn } from "./columns";

export interface ImportRequest {
	path: string;
	body: Record<string, unknown>;
}

export interface ImportSpec {
	/** Only these form fields, in this order. Default: every field of the add form. */
	fields?: string[];
	/** Form fields left out: the server does not store them when a row is created. */
	omit?: string[];
	/** Fields that must be filled here although the form treats them as optional. */
	require?: string[];
	/** Columns written out by hand, for data without a matching add form. */
	columns?: ImportColumn[];
	/** Builds the request from the checked values, for endpoints with their own shape. */
	request?: (
		values: Record<string, unknown>,
	) => ImportRequest | { errors: Record<string, string> };
	/** Endpoint that checks and stores many rows in one transaction. */
	batch?: string;
	/** Fields that may not repeat within one file. */
	unique?: string[];
	/** Tables whose import page is linked from this one. */
	related?: string[];
	/** Instructions for this data, shown on the page and in the "Panduan" sheet. */
	notes?: string[];
}

const LETTERS = ["A", "B", "C", "D", "E"] as const;

const QUESTION_TYPES = [
	{ value: "SINGLE_CHOICE", label: "Pilihan ganda" },
	{ value: "MULTIPLE_CHOICE", label: "Pilihan ganda kompleks" },
	{ value: "SHORT_ANSWER", label: "Isian singkat" },
	{ value: "ESSAY", label: "Esai" },
];

/** One exam question; exported for the tests. */
export function questionRequest(
	values: Record<string, unknown>,
): ImportRequest | { errors: Record<string, string> } {
	const type = String(values.question_type);
	const key = String(values.correct ?? "").trim();
	const filled = LETTERS.map((letter) =>
		String(values[`option_${letter.toLowerCase()}`] ?? "").trim(),
	);
	const count = filled.filter(Boolean).length;
	const errors: Record<string, string> = {};
	const options = type.endsWith("_CHOICE") ? filled.slice(0, count) : [];
	let correct: string | string[] | undefined;
	if (type.endsWith("_CHOICE")) {
		if (count < 2) errors.option_a = "Isi minimal dua pilihan jawaban.";
		else if (options.some((option) => !option)) {
			errors.option_a =
				"Pilihan jawaban harus berurutan tanpa ada yang kosong.";
		}
		const letters = key
			.toUpperCase()
			.split(/[\s,;]+/)
			.filter(Boolean);
		const known = letters.every((letter) => {
			const index = LETTERS.indexOf(letter as (typeof LETTERS)[number]);
			return index >= 0 && index < count;
		});
		if (!letters.length || !known) {
			errors.correct = "Isi huruf pilihan yang benar, mis. B atau A,C.";
		} else if (type === "SINGLE_CHOICE" && letters.length > 1) {
			errors.correct = "Pilihan ganda hanya punya satu jawaban benar.";
		}
		correct = type === "SINGLE_CHOICE" ? letters[0] : [...new Set(letters)];
	} else if (type === "SHORT_ANSWER") {
		correct = key
			.split(";")
			.map((answer) => answer.trim())
			.filter(Boolean);
		if (!correct.length) errors.correct = "Isi jawaban yang diterima.";
	}
	if (Object.keys(errors).length) return { errors };
	return {
		path: `/api/v1/cbt/banks/${encodeURIComponent(String(values.bank_id))}/questions`,
		body: {
			question_type: type,
			prompt: values.prompt,
			options,
			answer_key: correct === undefined ? {} : { correct },
		},
	};
}

export const IMPORT_SPECS: Record<string, ImportSpec> = {
	// Students & admissions
	mod_students: {
		batch: "/api/v1/students/import",
		unique: ["nik", "nis", "nisn"],
		related: ["core_guardianships"],
		notes: [
			"NIK yang sudah terdaftar di lembaga ini ditolak, jadi berkas yang sama aman diunggah ulang.",
			"Siapkan rombel di menu Akademik lebih dulu bila siswa langsung ditempatkan di kelas.",
		],
	},
	core_guardianships: {
		columns: [
			{
				name: "student_id",
				label: "Siswa",
				kind: "reference",
				ref: "mod_students",
				required: true,
			},
			{
				name: "relation",
				label: "Hubungan",
				kind: "choice",
				required: false,
				hint: "Kosong berarti wali.",
				options: [
					{ value: "AYAH", label: "Ayah" },
					{ value: "IBU", label: "Ibu" },
					{ value: "WALI", label: "Wali" },
				],
			},
			{
				name: "nik",
				label: "NIK wali",
				kind: "text",
				required: true,
				pattern: "^\\d{16}$",
				patternMessage: "NIK harus 16 digit angka.",
				hint: "16 digit sesuai KTP.",
				example: "3512150312800001",
			},
			{
				name: "full_name",
				label: "Nama wali",
				kind: "text",
				required: true,
				maxLength: 200,
				example: "Ahmad Contoh",
			},
			{
				name: "birth_date",
				label: "Tanggal lahir wali",
				kind: "date",
				required: true,
				example: "31/12/1980",
			},
			{
				name: "gender",
				label: "Jenis kelamin wali",
				kind: "choice",
				required: false,
				options: [
					{ value: "L", label: "Laki-laki" },
					{ value: "P", label: "Perempuan" },
				],
				hint: "Hanya untuk wali; ayah dan ibu terisi otomatis.",
			},
			{ name: "phone", label: "Telepon", kind: "text", required: false },
			{ name: "occupation", label: "Pekerjaan", kind: "text", required: false },
		],
		request: (guardian) => ({
			path: "/api/v1/students/guardians",
			body: { ...guardian, relation: guardian.relation || "WALI" },
		}),
		related: ["mod_students"],
		notes: [
			"Impor data siswa lebih dulu; satu baris untuk satu pasangan siswa dan wali.",
			"Wali dengan beberapa anak ditulis pada beberapa baris dengan NIK yang sama.",
			"Wali yang NIK-nya sudah terdaftar memakai data orang yang tersimpan; nama dan tanggal lahirnya tidak diubah.",
		],
	},
	ppdb_applications: {
		omit: [
			"status",
			"test_score",
			"note",
			"form_fee_minor",
			"fee_status",
			"fee_channel",
			"fee_paid_on",
			"fee_account_label",
			"fee_sender_name",
			"fee_reason",
		],
		unique: ["nik"],
		notes: [
			"Buka gelombang penerimaan lebih dulu. Nomor pendaftaran dibuat otomatis.",
		],
	},

	// Employees
	mod_employees: {
		batch: "/api/v1/employees/import",
		fields: [
			"nik",
			"full_name",
			"birth_place",
			"birth_date",
			"gender",
			"marital_status",
			"spouse_name",
			"gtk_type",
			"position",
			"employment_type",
			"employee_class",
			"employment_status",
			"functional_role",
			"functional_position",
			"nip",
			"nuptk",
			"nidn",
			"nidk",
			"nup",
			"started_on",
			"appointed_on",
			"phone",
			"email",
		],
		unique: ["nik", "nip", "nuptk", "nidn"],
		notes: [
			'Pegawai hasil impor berstatus "Perlu ditinjau" sampai datanya diperiksa.',
			"Riwayat pendidikan dan berkas ijazah dilengkapi dari halaman detail pegawai.",
		],
	},
	hr_positions: { unique: ["name"] },
	hr_position_assignments: {
		omit: ["assignment_kind", "tmt", "status", "notes"],
	},
	mod_time_off_balances: { omit: ["used_days"] },

	// Academic
	edu_subjects: { omit: ["report_order", "levels"], unique: ["code"] },
	edu_rooms: { unique: ["code"] },
	edu_grade_levels: { unique: ["name"] },
	edu_specializations: { unique: ["code"] },
	edu_study_groups: {
		notes: ["Siapkan semester dan tingkat kelas lebih dulu."],
	},
	edu_teaching_assignments: {
		omit: ["group_label"],
		notes: ["Siapkan mata pelajaran, rombel, dan data guru lebih dulu."],
	},
	edu_schedules: {
		fields: [
			"period_id",
			"study_group_id",
			"subject",
			"employee_id",
			"day_of_week",
			"starts_minute",
			"ends_minute",
			"room",
		],
		notes: [
			"Impor ini untuk jadwal yang berulang setiap pekan. Pola siklus dan tanggal khusus diatur dari layar Jadwal.",
		],
	},
	edu_calendar_events: { omit: ["is_effective_day", "note"] },
	grd_learning_objectives: {},
	pst_kitabs: { omit: ["level_label"] },
	pt_faculties: { unique: ["code"] },
	pt_study_programs: { unique: ["code"] },
	pt_courses: {
		omit: ["prerequisite_course_id"],
		unique: ["code"],
		notes: ["Prasyarat mata kuliah dilengkapi setelah impor."],
	},
	pt_class_offerings: {
		omit: ["schedule_label"],
		notes: [
			"Hari, jam mulai, dan jam selesai diisi bersamaan. Baris yang jadwalnya bentrok ditolak.",
			"Untuk kelas yang bertemu lebih dari sekali sepekan, tambahkan pertemuan lainnya lewat Edit setelah impor.",
		],
	},
	pt_prior_courses: {
		notes: [
			"Siapkan data mahasiswa dan mata kuliah lebih dulu. Satu baris untuk satu mata kuliah yang sudah lulus.",
		],
	},

	// Boarding & student affairs
	edu_dormitories: { unique: ["name"] },
	edu_dorm_placements: {
		omit: ["starts_on", "ends_on", "status"],
		notes: ["Penempatan berlaku mulai tanggal disimpan."],
	},
	pst_halaqahs: {},
	saf_extracurriculars: { unique: ["name"] },
	saf_discipline_points: {
		fields: ["student_id", "points", "category", "note", "recorded_on"],
	},
	ind_partners_dudi: { omit: ["mou_document_key"] },
	ind_pkl_placements: {},
	alm_alumni: {},

	// Library & exams
	lib_catalog_books: {},
	cbt_question_banks: { related: ["cbt_questions"] },
	cbt_questions: {
		columns: [
			{
				name: "bank_id",
				label: "Bank soal",
				kind: "reference",
				ref: "cbt_question_banks",
				required: true,
			},
			{
				name: "question_type",
				label: "Jenis soal",
				kind: "choice",
				options: QUESTION_TYPES,
				required: true,
			},
			{
				name: "prompt",
				label: "Pertanyaan",
				kind: "text",
				required: true,
				maxLength: 5000,
				example: "Ibu kota Indonesia adalah …",
			},
			...LETTERS.map(
				(letter): ImportColumn => ({
					name: `option_${letter.toLowerCase()}`,
					label: `Pilihan ${letter}`,
					kind: "text",
					required: false,
					hint: "Hanya untuk pilihan ganda.",
				}),
			),
			{
				name: "correct",
				label: "Kunci jawaban",
				kind: "text",
				required: false,
				hint: "Pilihan ganda: huruf (B). Pilihan ganda kompleks: beberapa huruf (A,C). Isian singkat: jawaban yang diterima, dipisah titik koma. Esai: kosongkan.",
				example: "B",
			},
		],
		request: questionRequest,
		related: ["cbt_question_banks"],
		notes: [
			"Buat bank soal lebih dulu.",
			"Gambar, audio, dan soal menjodohkan ditambahkan dari halaman bank soal.",
		],
	},

	// Finance
	mod_accounts: { unique: ["code"] },
	mod_budgets: {},
	mod_invoices: {
		columns: [
			{
				name: "student_id",
				label: "Peserta didik",
				kind: "reference",
				ref: "mod_students",
				required: true,
			},
			{
				name: "label",
				label: "Nama tagihan",
				kind: "text",
				required: true,
				maxLength: 200,
				example: "SPP Januari 2027",
			},
			{
				name: "amount_minor",
				label: "Jumlah",
				kind: "money",
				required: true,
				min: 1,
			},
		],
		request: ({ student_id, label, amount_minor }) => ({
			path: "/api/v1/invoicing",
			body: { student_id, items: [{ label, amount_minor }] },
		}),
		notes: [
			"Satu baris menjadi satu tagihan dengan nomor otomatis dan jatuh tempo 30 hari sejak disimpan.",
			"Berkas yang sama jangan diunggah dua kali setelah tersimpan: tagihannya akan dibuat lagi.",
		],
	},
	kop_members: { unique: ["member_no"] },

	// Assets, inventory, shops
	mod_assets: { unique: ["asset_code"] },
	mod_inventory_warehouses: { unique: ["code"] },
	mod_inventory_items: { unique: ["sku"] },
	pos_products: { unique: ["sku", "barcode"] },
	pos_categories: { unique: ["name"] },
	pos_suppliers: { omit: ["status"] },
	shp_products: {},

	// Courses, transport, guest house, OBE
	crs_programs: { unique: ["code"] },
	crs_competency_units: { omit: ["min_score"] },
	crs_enrollments: { omit: ["status"] },
	trn_vehicles: { unique: ["plate_no"] },
	trn_routes: {},
	trn_passengers: {},
	gst_rooms: { unique: ["name"] },
	obe_outcomes: {},
	obe_course_maps: {},
};
