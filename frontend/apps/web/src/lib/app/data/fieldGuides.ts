// How to fill in a column, the same on every screen that shows it: where the suggestions come
// from, an example, and the limits the database keeps. A view's own `fields` win over these.

import type { FieldOverride } from "../../shared/core/types";
import { CARD_CATEGORIES } from "../../modules/governance/id-cards/design";
import { EDUCATION_LEVELS } from "../../modules/hr/common";

const SLUG: FieldOverride = {
	pattern: "^[a-z0-9\\-]{1,60}$",
	patternMessage: "Hanya huruf kecil, angka, dan tanda hubung.",
	placeholder: "misalnya: tentang-kami",
	hint: "Bagian akhir alamat halaman. Huruf kecil, angka, dan tanda hubung.",
};
const SUBJECT: FieldOverride = {
	suggest: { list: "subjects" },
	hint: "Pilih mata pelajaran yang disarankan agar sama dengan data mapel.",
};
const PERCENT: FieldOverride = { min: 0, max: 100, hint: "0 sampai 100." };
const YEAR: FieldOverride = {
	min: 1900,
	max: 2200,
	placeholder: "misalnya: 2026",
	hint: "Empat angka tahun.",
};
const SEMESTER: FieldOverride = {
	suggest: { list: "periods" },
	placeholder: "misalnya: Ganjil 2026/2027",
};
const FROM_DATA = "Pilih bila orangnya sudah terdata; namanya terisi sendiri.";
const NOT_IN_DATA = "Kosongkan bila orangnya sudah dipilih dari data.";
const suggestions = (...labels: string[]): FieldOverride => ({
	kind: "text",
	options: labels.map((label) => ({ value: label, label })),
});

const LATITUDE: FieldOverride = { min: -90, max: 90 };
const LONGITUDE: FieldOverride = { min: -180, max: 180 };
/** Records made on the day itself start with that day. */
const TODAY: FieldOverride = { initial: "CURRENT_DATE" };
const GRADE_POINT: FieldOverride = { min: 0, max: 4, hint: "0 sampai 4." };

export const FIELD_GUIDES: Record<string, Record<string, FieldOverride>> = {
	ai_settings: { daily_question_limit: { min: 1, max: 10000 } },
	alm_alumni: {
		person_id: { kind: "entity", label: "Pilih dari data", hint: FROM_DATA },
		full_name: { required: false, hint: NOT_IN_DATA },
		graduation_year: YEAR,
		last_level: {
			...suggestions(...EDUCATION_LEVELS.map(({ value }) => value)),
			hint: "Jenjang yang diluluskan di lembaga ini.",
		},
		occupation: { placeholder: "misalnya: Guru, wirausaha, mahasiswa" },
		employer: { placeholder: "Nama kantor, usaha, atau kampus" },
	},
	alm_posts: { contact: { placeholder: "Nomor telepon atau email" } },
	bk_classical_services: { held_on: TODAY },
	bk_home_visits: { visited_on: TODAY },
	bk_programs: {
		target_group: { placeholder: "misalnya: Siswa kelas VII" },
		objective: { placeholder: "Hasil yang ingin dicapai" },
		evaluation: { placeholder: "Cara menilai hasil program" },
		planned_hours: { hint: "Jumlah jam dalam satu tahun ajaran." },
	},
	cbt_exams: { duration_minutes: { min: 1, max: 600, hint: "Dalam menit." } },
	cbt_question_banks: { subject: SUBJECT },
	cms_blog_categories: { slug: SLUG },
	cms_pages: { slug: SLUG },
	cms_websites: { slug: SLUG },
	crs_assessments: { assessed_on: TODAY, score: PERCENT },
	crs_batches: { quota: { min: 1, hint: "Jumlah peserta paling banyak." } },
	crs_competency_units: { min_score: PERCENT },
	crs_enrollments: { enrolled_on: TODAY },
	crs_placements: {
		role_title: { placeholder: "misalnya: Staf administrasi" },
	},
	crs_programs: { duration_hours: { min: 1 } },
	crs_sessions: { session_no: { min: 1 } },
	cur_teaching_modules: { subject: SUBJECT },
	edu_dorm_placements: {
		room: { placeholder: "misalnya: Kamar 3", hint: "Nama atau nomor kamar." },
	},
	edu_dormitories: { capacity: { min: 1, max: 500 } },
	edu_grade_levels: {
		sequence: { hint: "Urutan naik kelas, misalnya 7 untuk kelas VII." },
	},
	edu_promotion_batches: {
		academic_year_to: {
			suggest: { list: "academic-years" },
			placeholder: "misalnya: 2027/2028",
		},
	},
	edu_promotion_items: { average_score: PERCENT, attendance_pct: PERCENT },
	edu_rooms: { capacity: { min: 1 } },
	edu_schedules: { subject: SUBJECT, room: { suggest: { list: "rooms" } } },
	edu_study_groups: { quota: { min: 1, max: 200 } },
	edu_subjects: {
		kktp_default: PERCENT,
		report_order: { hint: "Nomor urut mapel di rapor." },
	},
	edu_tahfidz_logs: {
		juz: { min: 1, max: 30 },
		ayah_from: { min: 1, max: 286 },
		ayah_to: { min: 1, max: 286 },
	},
	edu_teaching_assignments: {
		group_label: { placeholder: "misalnya: Kelompok A" },
	},
	edu_time_slots: {
		label: { placeholder: "misalnya: Jam ke-1, Istirahat" },
		sequence: { hint: "Urutan dalam satu hari." },
	},
	fo_visitors: {
		organization: { placeholder: "Asal instansi, boleh kosong" },
		host_person_id: {
			kind: "entity",
			ref: "core_persons",
			label: "Orang yang dituju",
			hint: "Pilih bila orangnya sudah terdata.",
		},
		host_name: { label: "Nama yang dituju", hint: NOT_IN_DATA },
	},
	grd_assessment_rules: { weight_pct: PERCENT, kktp: PERCENT },
	grd_components: { subject: SUBJECT, weight_pct: PERCENT, kktp: PERCENT },
	grd_scores: { score: PERCENT },
	gst_bookings: {
		check_in: { label: "Tanggal masuk", initial: "CURRENT_DATE" },
		check_out: { initial: "CURRENT_DATE + 1" },
		guest_count: { min: 1 },
	},
	gst_rooms: { capacity: { min: 1, max: 50 } },
	ind_partners_dudi: {
		sector: { placeholder: "misalnya: Otomotif, perhotelan" },
	},
	ind_pkl_daily_journals: { latitude: LATITUDE, longitude: LONGITUDE },
	ind_pkl_placements: {
		mentor_name: { hint: "Pembimbing dari tempat PKL, bukan guru." },
	},
	ins_plans: {
		payer_person_id: {
			kind: "entity",
			ref: "core_persons",
			label: "Pembayar",
			hint: "Siswa, wali, atau pegawai yang mencicil.",
		},
		installment_count: { min: 1, max: 60 },
	},
	jrn_issues: { year: YEAR, volume: { min: 1 }, number: { min: 1 } },
	jrn_journals: { doi_prefix: { placeholder: "misalnya: 10.12345" } },
	kop_loans: {
		disbursed_on: TODAY,
		tenor_months: { min: 1, max: 120, hint: "Lama angsuran dalam bulan." },
	},
	kop_members: {
		joined_on: TODAY,
		person_id: { kind: "entity", label: "Pilih dari data", hint: FROM_DATA },
		full_name: { required: false, hint: NOT_IN_DATA },
	},
	kop_savings: {
		direction: { label: "Setor atau tarik", initial: "IN" },
		recorded_on: TODAY,
	},
	lib_catalog_books: {
		ddc: { placeholder: "misalnya: 297.1", hint: "Nomor kelas buku Dewey." },
		published_year: { ...YEAR, min: 1400 },
	},
	lms_assignments: { max_score: { min: 1, max: 1000 } },
	lms_courses: { subject: SUBJECT },
	lms_lessons: { position: { min: 1, hint: "Urutan materi di kelas." } },
	lms_quizzes: { kktp: PERCENT, question_count: { min: 1 } },
	lppm_bkd_summaries: { period_label: SEMESTER },
	lppm_campus_activities: { activity_date: TODAY },
	lppm_outputs_hki: {
		identifier: {
			label: "Nomor DOI atau HKI",
			placeholder: "misalnya: 10.1234/abc",
		},
	},
	mod_applicants: {
		nik: {
			pattern: "^\\d{16}$",
			patternMessage: "NIK harus 16 digit angka.",
			hint: "16 digit sesuai KTP.",
		},
		position: {
			hint: "Jabatan yang dilamar.",
			placeholder: "misalnya: Guru Matematika",
		},
		source: {
			...suggestions(
				"Situs lembaga",
				"Media sosial",
				"Bursa kerja",
				"Rekomendasi",
				"Datang langsung",
			),
			hint: "Dari mana pelamar tahu lowongan ini.",
		},
		highest_education: suggestions(
			...EDUCATION_LEVELS.map(({ value }) => value),
		),
	},
	mod_appraisal_cycles: { period: SEMESTER },
	mod_asset_loans: {
		borrower: {
			suggest: { list: "persons" },
			hint: "Ketik nama; orang yang sudah terdata disarankan.",
		},
	},
	mod_assets: {
		acquired_at: TODAY,
		useful_life_months: { min: 1, hint: "Dipakai menghitung penyusutan." },
	},
	mod_attendance: {
		attendance_date: TODAY,
		latitude: LATITUDE,
		longitude: LONGITUDE,
	},
	mod_budgets: {
		period: {
			suggest: { list: "academic-years" },
			placeholder: "misalnya: 2026 atau 2026/2027",
			hint: "Tahun anggaran.",
		},
	},
	mod_employee_educations: { year_in: YEAR, year_out: YEAR },
	mod_employees: {
		position: { placeholder: "misalnya: Guru kelas" },
		nip: { hint: "18 angka, hanya untuk ASN." },
		nuptk: { hint: "16 angka." },
		nidn: { hint: "10 angka, untuk dosen tetap." },
		nidk: { hint: "10 angka, untuk dosen dengan perjanjian kerja." },
		nup: { hint: "Untuk dosen tidak tetap dan tutor." },
	},
	mod_id_card_templates: {
		category: {
			kind: "select",
			options: CARD_CATEGORIES.map(([value, label]) => ({ value, label })),
		},
		width_mm: { min: 1, showWhen: { field: "size_code", in: ["CUSTOM"] } },
		height_mm: { min: 1, showWhen: { field: "size_code", in: ["CUSTOM"] } },
		// Nothing reads it yet.
		access_role: { hidden: true },
	},
	mod_letters: {
		letter_date: TODAY,
		recipient: { placeholder: "misalnya: Kepala Dinas Pendidikan" },
		classification_code: { placeholder: "misalnya: 421.3" },
	},
	mod_students: { entry_year: YEAR },
	obe_attainments: { period_label: SEMESTER, attained_percent: PERCENT },
	obe_course_maps: { contribution_percent: { ...PERCENT, min: 1 } },
	obe_outcomes: {
		program_code: {
			suggest: { list: "study-programs", store: "hint" },
			hint: "Kode program studi, seperti di data prodi.",
		},
		target_percent: PERCENT,
	},
	pos_outlets: { opening_hours: { placeholder: "misalnya: 07.00–15.00" } },
	pos_products: {
		min_stock: { hint: "Peringatan muncul bila stok di bawah angka ini." },
	},
	ppdb_applications: {
		origin_school: { placeholder: "Nama sekolah sebelumnya" },
		test_score: { min: 0, max: 100, hint: "0 sampai 100, bila ada tes masuk." },
	},
	ppdb_waves: { quota: { min: 1, hint: "Jumlah siswa yang diterima." } },
	pst_halaqahs: {
		schedule_label: { placeholder: "misalnya: Senin–Kamis, ba’da Subuh" },
	},
	pst_kitabs: {
		fan: { placeholder: "misalnya: Fikih, Nahwu" },
		level_label: { placeholder: "misalnya: Ula, Wustha" },
	},
	pst_room_inspections: { inspector_name: { suggest: { list: "employees" } } },
	pst_tahfidz_exams: { examined_on: TODAY },
	pst_visits: {
		slot_label: { placeholder: "misalnya: Pagi 08.00–11.00" },
	},
	pt_bap_logs: { held_on: TODAY },
	pt_class_offerings: {
		capacity: { min: 1 },
		period_id: { label: "Semester akademik" },
		course_id: { label: "Mata kuliah" },
		class_code: { placeholder: "misalnya: A" },
		schedule_label: { placeholder: "misalnya: Kuliah blok 5–16 Januari" },
		room: { suggest: { list: "rooms" } },
	},
	pt_grades: {
		course_id: { label: "Mata kuliah" },
		numeric_score: PERCENT,
		grade_point: GRADE_POINT,
	},
	pt_kkn_daily_logs: { latitude: LATITUDE, longitude: LONGITUDE },
	pt_kkn_groups: { village: { label: "Desa atau kelurahan" } },
	pt_krs_entries: {
		period_id: { label: "Semester akademik" },
		semester: {
			label: "Semester ke",
			min: 1,
			max: 14,
			hint: "Semester kuliah mahasiswa, misalnya 3.",
		},
	},
	pt_krs_items: {
		student_id: { label: "Mahasiswa" },
		offering_id: { label: "Kelas kuliah" },
	},
	pt_mbkm_rpl_conversions: { sks: { min: 1, max: 30 } },
	pt_student_semesters: {
		semester_no: { min: 1, max: 14 },
		ips: GRADE_POINT,
		ipk: GRADE_POINT,
	},
	pt_study_programs: {
		accreditation: suggestions(
			"Unggul",
			"Baik Sekali",
			"Baik",
			"A",
			"B",
			"C",
			"Terakreditasi Sementara",
			"Belum terakreditasi",
		),
	},
	pt_tracer_studies: { graduation_year: YEAR },
	qa_rtm_minutes: { held_on: TODAY },
	qa_spme_accreditations: {
		score: { min: 0, max: 400, hint: "0 sampai 400." },
	},
	qa_spmi_standards: { version: { placeholder: "misalnya: 1.0" } },
	saf_discipline_points: {
		category: {
			...suggestions(
				"Kehadiran",
				"Kerapian",
				"Kedisiplinan",
				"Kesopanan",
				"Ibadah",
				"Kebersihan",
				"Perkelahian",
				"Perusakan barang",
				"Prestasi",
			),
			hint: "Jenis pelanggaran, atau Prestasi untuk hal yang baik.",
		},
		points: { min: 0, max: 100 },
		sanction: { hint: "Kosongkan bila belum ada sanksi." },
	},
	saf_student_orgs: {
		period_label: { label: "Masa bakti" },
		period_id: { label: "Semester", hint: "Kosong berarti semester berjalan." },
	},
	trn_passengers: {
		person_id: { kind: "entity", label: "Pilih dari data", hint: FROM_DATA },
		passenger_name: { required: false, hint: NOT_IN_DATA },
		stop_name: { placeholder: "misalnya: Depan masjid Al-Ikhlas" },
	},
	trn_vehicles: {
		capacity: { min: 1, max: 100 },
		driver_name: { suggest: { list: "employees" } },
	},
	zis_distributions: { distributed_on: TODAY },
	zis_receipts: { received_on: TODAY, method: { initial: "CASH" } },
};
