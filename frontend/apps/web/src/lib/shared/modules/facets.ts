// Modul "faset": fitur yang sejak awal ada di modul induk lalu dijadikan modul
// sendiri (cermin `backend/crates/edutren-shared/src/facets.rs`). Layarnya memakai
// konfigurasi layar induk apa adanya; data tetap dibaca/ditulis lewat modul induk
// (`dataModule`), sedangkan menu dan pemasangan mengikuti kode faset.
import { EDUCATION_MODULES } from "./education";
import { FINANCE_MODULES } from "./finance";
import { HIGHER_MODULES } from "./higher";
import type { ModuleUi, ViewConfig } from "./types";
import { WEB_MODULES } from "./web";

const HOSTS: ModuleUi[] = [
	...EDUCATION_MODULES,
	...FINANCE_MODULES,
	...HIGHER_MODULES,
	...WEB_MODULES,
];

/** Tabel induk yang datanya milik faset: faset -> { host, tables }. */
export const FACET_TABLES: Record<string, { host: string; tables: string[] }> =
	{
		timetable: {
			host: "academic",
			tables: ["edu_schedules", "edu_schedule_substitutions", "edu_time_slots"],
		},
		report_cards: {
			host: "academic",
			tables: [
				"rpt_cards",
				"rpt_cocurricular",
				"rpt_dispensations",
				"rpt_extracurricular_grades",
				"rpt_report_periods",
				"rpt_templates",
			],
		},
		course_registration: {
			host: "academic",
			tables: [
				"pt_krs_entries",
				"pt_krs_items",
				"pt_grades",
				"pt_student_semesters",
			],
		},
		thesis: {
			host: "academic",
			tables: ["pt_theses", "pt_yudisium_graduations", "pt_ceremonies"],
		},
		admissions: {
			host: "students",
			tables: ["ppdb_applications", "ppdb_waves"],
		},
		tahfidz: {
			host: "boarding",
			tables: [
				"edu_tahfidz_logs",
				"pst_tahfidz_exams",
				"pst_halaqahs",
				"pst_halaqah_members",
			],
		},
		permits: { host: "boarding", tables: ["edu_leave_permits", "pst_visits"] },
		health: { host: "boarding", tables: ["edu_health_visits"] },
		discipline: {
			host: "student_affairs",
			tables: ["saf_discipline_points", "saf_warning_letters"],
		},
		payments: { host: "invoicing", tables: ["mod_invoice_payment_charges"] },
		question_bank: {
			host: "cbt",
			tables: ["cbt_question_banks", "cbt_questions"],
		},
		lecturer_workload: {
			host: "lppm_activities",
			tables: ["lppm_bkd_summaries"],
		},
		// Kartu, PIN, dan batas harian sudah ada di dompet; faset tanpa tabel sendiri.
		cashless_card: { host: "wallet", tables: [] },
	};

/** Faset pemilik tabel induk, bila ada. */
export function facetOfTable(table: string): string | undefined {
	for (const [code, facet] of Object.entries(FACET_TABLES)) {
		if (facet.tables.includes(table)) return code;
	}
	return undefined;
}

/** Layar induk dengan kunci `key`, ditandai agar data tetap lewat modul induk. */
function hostView(host: string, key: string): ViewConfig {
	const module = HOSTS.find((candidate) => candidate.code === host);
	const view = module?.views.find((candidate) => candidate.key === key);
	if (!view) throw new Error(`Layar ${host}/${key} tidak ada untuk faset`);
	return { ...view, dataModule: host };
}

const PONDOK = ["PESANTREN"] as const;
const SCHOOLS = ["FORMAL", "PESANTREN", "DINIYAH", "NON_FORMAL"] as const;
const CAMPUS = ["HIGHER_ED"] as const;
const NOT_COURSE = ["FORMAL", "PESANTREN", "DINIYAH", "HIGHER_ED"] as const;

export const FACET_MODULES: ModuleUi[] = [
	{
		code: "timetable",
		label: "Jadwal Pelajaran",
		icon: "calendar",
		description:
			"Jam pelajaran, jadwal pekanan per rombel tanpa bentrok guru dan ruang, serta guru pengganti saat ada yang berhalangan.",
		views: [
			{
				...hostView("academic", "jadwal-pekanan"),
				key: "jadwal-pekanan",
				table: "edu_schedules",
			},
			{
				...hostView("academic", "jadwal"),
				key: "jadwal",
				table: "edu_schedules",
			},
			{
				...hostView("academic", "jam-pelajaran"),
				key: "jam-pelajaran",
				table: "edu_time_slots",
			},
			{
				...hostView("academic", "pengganti"),
				key: "pengganti",
				table: "edu_schedule_substitutions",
			},
		],
	},
	{
		code: "report_cards",
		label: "Rapor",
		icon: "file-text",
		description:
			"Periode rapor, templat, rapor Kurikulum Merdeka/RDM/diniyah, kokurikuler, nilai ekskul, dan dispensasi dari satu data nilai.",
		units: [...SCHOOLS],
		views: [
			{ ...hostView("academic", "rapor"), key: "rapor", table: "rpt_cards" },
			{
				...hostView("academic", "periode-rapor"),
				key: "periode-rapor",
				table: "rpt_report_periods",
			},
			{
				...hostView("academic", "templat-rapor"),
				key: "templat-rapor",
				table: "rpt_templates",
			},
			{
				...hostView("academic", "kokurikuler"),
				key: "kokurikuler",
				table: "rpt_cocurricular",
			},
			{
				...hostView("academic", "nilai-ekskul"),
				key: "nilai-ekskul",
				table: "rpt_extracurricular_grades",
			},
			{
				...hostView("academic", "dispensasi"),
				key: "dispensasi",
				table: "rpt_dispensations",
			},
		],
	},
	{
		code: "course_registration",
		label: "Perkuliahan & KRS",
		icon: "clipboard-check",
		description:
			"Pengisian dan persetujuan KRS, nilai mata kuliah, status semester, dan KHS mahasiswa.",
		units: [...CAMPUS],
		views: [
			{ ...hostView("academic", "krs"), key: "krs", table: "pt_krs_entries" },
			{
				...hostView("academic", "krs-item"),
				key: "krs-item",
				table: "pt_krs_items",
			},
			{
				...hostView("academic", "nilai-mk"),
				key: "nilai-mk",
				table: "pt_grades",
			},
			{
				...hostView("academic", "status-semester"),
				key: "status-semester",
				table: "pt_student_semesters",
			},
			{
				...hostView("academic", "khs"),
				key: "khs",
				table: "pt_student_semesters",
			},
		],
	},
	{
		code: "thesis",
		label: "Tugas Akhir & Wisuda",
		icon: "graduation",
		description:
			"Pengajuan judul, bimbingan, dan sidang tugas akhir, lalu yudisium dan wisuda.",
		units: [...CAMPUS],
		views: [
			{
				...hostView("academic", "tugas-akhir"),
				key: "tugas-akhir",
				table: "pt_theses",
			},
			{
				...hostView("academic", "yudisium"),
				key: "yudisium",
				table: "pt_yudisium_graduations",
			},
			{
				...hostView("academic", "wisuda"),
				key: "wisuda",
				table: "pt_ceremonies",
			},
		],
	},
	{
		code: "admissions",
		label: "PPDB & PMB Online",
		icon: "user-plus",
		description:
			"Gelombang pendaftaran dan berkas calon siswa, santri, atau mahasiswa sampai diterima dan daftar ulang.",
		views: [
			{
				...hostView("students", "ppdb-pendaftar"),
				key: "ppdb-pendaftar",
				table: "ppdb_applications",
			},
			{
				...hostView("students", "ppdb-gelombang"),
				key: "ppdb-gelombang",
				table: "ppdb_waves",
			},
		],
	},
	{
		code: "tahfidz",
		label: "Tahfidz & Hafalan",
		icon: "book-open",
		description:
			"Halaqah tahfidz, setoran dan muraja'ah harian, ujian tahfidz, serta progres hafalan untuk wali.",
		units: [...PONDOK],
		views: [
			{
				...hostView("boarding", "tahfidz"),
				key: "tahfidz",
				table: "edu_tahfidz_logs",
			},
			{
				...hostView("boarding", "halaqah"),
				key: "halaqah",
				table: "pst_halaqahs",
			},
			{
				...hostView("boarding", "anggota-halaqah"),
				key: "anggota-halaqah",
				table: "pst_halaqah_members",
			},
			{
				...hostView("boarding", "setoran"),
				key: "setoran",
				table: "edu_tahfidz_logs",
			},
			{
				...hostView("boarding", "ujian-tahfidz"),
				key: "ujian-tahfidz",
				table: "pst_tahfidz_exams",
			},
		],
	},
	{
		code: "permits",
		label: "Perizinan & Kunjungan",
		icon: "door",
		description:
			"Izin keluar dan pulang santri dengan kode QR, serta jadwal sambang wali.",
		units: [...PONDOK],
		views: [
			{
				...hostView("boarding", "izin"),
				key: "izin",
				table: "edu_leave_permits",
			},
			{
				...hostView("boarding", "sambang"),
				key: "sambang",
				table: "pst_visits",
			},
		],
	},
	{
		code: "health",
		label: "Kesehatan Santri",
		icon: "stethoscope",
		description:
			"Kunjungan poskestren/UKS, keluhan dan tindakan, serta kabar sakit ke wali.",
		units: [...PONDOK],
		views: [
			{
				...hostView("boarding", "kesehatan"),
				key: "kesehatan",
				table: "edu_health_visits",
			},
		],
	},
	{
		code: "discipline",
		label: "Poin Pelanggaran & Pengasuhan",
		icon: "flag",
		description:
			"Poin pelanggaran dan prestasi siswa, batas sanksi, dan surat peringatan.",
		units: [...NOT_COURSE],
		views: [
			{
				...hostView("student_affairs", "poin"),
				key: "poin",
				table: "saf_discipline_points",
			},
			{
				...hostView("student_affairs", "sp"),
				key: "sp",
				table: "saf_warning_letters",
			},
		],
	},
	{
		code: "payments",
		label: "Pembayaran Online",
		icon: "credit-card",
		description:
			"Kanal pembayaran Payment Gateway (VA, QRIS, e-wallet, minimarket) dan riwayat tagihan yang dibuat lewat gateway.",
		views: [
			{
				key: "tagihan-gateway",
				table: "mod_invoice_payment_charges",
				label: "Tagihan gateway",
				singular: "Tagihan gateway",
				icon: "credit-card",
				columns: [
					"invoice_id",
					"provider",
					"amount_minor",
					"status",
					"created_at",
				],
				readonly: true,
				read: "FINANCE_READ",
				dataModule: "invoicing",
			},
		],
	},
	{
		code: "question_bank",
		label: "Bank Soal",
		icon: "database",
		description:
			"Bank soal yang dipakai bersama antar guru dan antar unit untuk ujian CBT.",
		views: [
			{
				...hostView("cbt", "bank-soal"),
				key: "bank-soal",
				table: "cbt_question_banks",
			},
			{ ...hostView("cbt", "soal"), key: "soal", table: "cbt_questions" },
		],
	},
	{
		code: "lecturer_workload",
		label: "BKD Dosen",
		icon: "briefcase",
		description:
			"Rekap beban kerja dosen per semester dari pengajaran, penelitian, pengabdian, dan penunjang.",
		units: [...CAMPUS],
		views: [
			{
				...hostView("lppm_activities", "bkd"),
				key: "bkd",
				table: "lppm_bkd_summaries",
			},
			{
				...hostView("lppm_activities", "bkd-data"),
				key: "bkd-data",
				table: "lppm_bkd_summaries",
			},
		],
	},
	{
		code: "cashless_card",
		label: "Kartu Non-Tunai & Uang Saku",
		icon: "wallet",
		description:
			"Kartu, gelang, atau QR uang saku pada dompet santri, lengkap dengan PIN dan batas belanja harian dari wali.",
		units: [...NOT_COURSE],
		views: [
			{
				...hostView("wallet", "dompet"),
				key: "kartu",
				label: "Kartu & batas belanja",
				singular: "Kartu",
				columns: [
					"card_uid",
					"person_id",
					"balance_minor",
					"daily_limit_minor",
					"spent_today_minor",
					"status",
				],
			},
		],
	},
];
