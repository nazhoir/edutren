// Tabel inti (core_*) dan kolom/tabel TARGET yang dibutuhkan UI lengkap tetapi belum ada
// di database. Setiap kolom target ditandai `target: true` agar tim backend tahu apa yang
// perlu ditambahkan (lihat docs/modules/<kode>.md bagian 6 dan 14).
import type { ColumnDef, ColumnKind, TableDef } from "../core/types";

export type ExtColumnDef = ColumnDef & { target?: boolean };

function c(
	name: string,
	kind: ColumnKind,
	opts: Partial<ExtColumnDef> = {},
): ExtColumnDef {
	const sql: Record<ColumnKind, string> = {
		uuid: "UUID",
		text: "TEXT",
		int: "INTEGER",
		decimal: "NUMERIC",
		money: "BIGINT",
		bool: "BOOLEAN",
		date: "DATE",
		datetime: "TIMESTAMPTZ",
		time: "TIME",
		json: "JSONB",
		bytes: "BYTEA",
		enum: "VARCHAR(30)",
	};
	return { name, sql: sql[kind], kind, required: false, ...opts };
}

const sys = (): ExtColumnDef[] => [
	c("id", "uuid", { notNull: true }),
	c("created_at", "datetime", { notNull: true, default: "NOW()" }),
];

function t(
	name: string,
	module: string,
	columns: ExtColumnDef[],
	target = false,
): TableDef & { target?: boolean } {
	return { name, module, unique: [], columns: [...sys(), ...columns], target };
}

const req = { required: true, notNull: true } as const;
const tgt = { target: true } as const;

export const CORE_TABLES: Record<string, TableDef & { target?: boolean }> = {
	core_persons: t("core_persons", "core", [
		c("nik", "text", { ...req, unique: true }),
		c("full_name", "text", req),
		c("birth_date", "date"),
		c("birth_place", "text"),
		c("gender", "enum", { enum: ["L", "P"] }),
		c("phone", "text"),
		c("email", "text"),
		c("address", "text", tgt),
	]),
	core_users: t("core_users", "core", [
		c("display_name", "text", req),
		c("email", "text", { ...req, unique: true }),
		c("person_id", "uuid", { ref: "core_persons" }),
		c("role_code", "text", req),
		c("status", "enum", {
			...req,
			enum: ["ACTIVE", "INVITED", "LOCKED", "DISABLED"],
			default: "'ACTIVE'",
		}),
		c("is_superadmin", "bool", { default: "FALSE" }),
		c("last_login_at", "datetime"),
	]),
	// K-66: `core_units` adalah tabel hantu. Tabel nyata untuk lembaga adalah
	// `core_institutions`; unit kerja internal ada di `core_org_units`.
	core_institutions: t("core_institutions", "core", [
		c("foundation_id", "uuid"),
		c("governance_mode", "enum", {
			...req,
			enum: ["STANDALONE", "MANAGED"],
		}),
		c("category", "enum", {
			...req,
			enum: ["FORMAL", "PESANTREN", "DINIYAH", "NON_FORMAL", "HIGHER_ED"],
		}),
		c("sub_type", "text"),
		c("reg_number", "text"),
		c("code", "text", { ...req, unique: true }),
		c("name", "text", req),
		c("short_name", "text"),
		c("npsn", "text"),
		c("nsm", "text"),
		c("nspp", "text"),
		c("nsmd", "text"),
		c("diniyah_type", "enum", { enum: ["PDF", "MDT", "SPM"] }),
		c("parent_institution_id", "uuid", { ref: "core_institutions" }),
		c("calendar", "enum", {
			enum: ["MASEHI", "HIJRI"],
			default: "'MASEHI'",
		}),
		c("timezone", "text", { default: "'Asia/Jakarta'" }),
	]),
	core_org_units: t("core_org_units", "core", [
		c("foundation_id", "uuid", { ...req }),
		c("institution_id", "uuid"),
		c("parent_id", "uuid"),
		c("code", "text", req),
		c("name", "text", req),
		c("kind", "enum", {
			...req,
			enum: ["YAYASAN", "SEKOLAH", "PRODI", "TU", "ASRAMA", "LAB", "LAINNYA"],
		}),
		c("status", "enum", {
			...req,
			enum: ["ACTIVE", "INACTIVE"],
			default: "'ACTIVE'",
		}),
		c("sort_order", "int", { default: "0" }),
		c("notes", "text"),
	]),
	core_guardianships: t("core_guardianships", "core", [
		c("student_id", "uuid", { ...req, ref: "mod_students" }),
		c("relation", "enum", { ...req, enum: ["AYAH", "IBU", "WALI"] }),
		c("guardian_person_id", "uuid", { ref: "core_persons" }),
		c("nik", "text", req),
		c("full_name", "text"),
		c("birth_date", "date"),
		c("gender", "text"),
		c("phone", "text"),
		c("email", "text"),
		c("occupation", "text"),
		c("address_line", "text"),
		c("is_primary", "bool"),
	]),
	core_audit_logs: t("core_audit_logs", "core", [
		c("user_id", "uuid", { ref: "core_users" }),
		c("module_code", "text"),
		c("action", "text", req),
		c("entity", "text"),
		c("entity_id", "uuid"),
		c("detail", "text"),
		c("ip_address", "text"),
	]),
	core_notifications: t(
		"core_notifications",
		"core",
		[
			c("audience", "enum", {
				...req,
				enum: ["admin", "guru", "siswa", "wali"],
			}),
			c("title", "text", req),
			c("body", "text"),
			c("link", "text"),
			c("kind", "enum", { enum: ["INFO", "ACTION", "WARNING"] }),
			c("read_at", "datetime"),
		],
		true,
	),
	core_announcements: t(
		"core_announcements",
		"core",
		[
			// Pengumuman milik satu lembaga (atau yayasan); portal hanya menampilkan milik lembaga peserta didik/pegawai.
			c("scope_type", "text", { default: "'INSTITUTION'" }),
			c("scope_id", "text"),
			c("title", "text", req),
			c("body", "text", req),
			c("audience", "enum", {
				...req,
				enum: ["SEMUA", "GURU", "SISWA", "WALI"],
			}),
			c("pinned", "bool", { default: "FALSE" }),
			c("published_at", "datetime"),
		],
		true,
	),
};

/** Tabel target modul (belum ada migrasi). */
export const TARGET_TABLES: Record<string, TableDef & { target?: boolean }> = {
	ppdb_waves: t(
		"ppdb_waves",
		"students",
		[
			c("name", "text", req),
			c("track", "enum", {
				...req,
				enum: ["DOMISILI", "PRESTASI", "AFIRMASI", "MUTASI", "REGULER"],
			}),
			c("academic_year_id", "uuid", { ref: "edu_academic_years" }),
			c("opens_on", "date", req),
			c("closes_on", "date", req),
			c("quota", "int", req),
			c("form_fee_minor", "money", { default: "0" }),
			c("status", "enum", {
				...req,
				enum: ["DRAFT", "OPEN", "CLOSED"],
				default: "'DRAFT'",
			}),
		],
		true,
	),
	ppdb_applications: t(
		"ppdb_applications",
		"students",
		[
			c("wave_id", "uuid", { ...req, ref: "ppdb_waves" }),
			c("registration_number", "text", req),
			c("nik", "text", req),
			c("full_name", "text", req),
			c("birth_date", "date", req),
			c("gender", "enum", { ...req, enum: ["L", "P"] }),
			c("origin_school", "text"),
			c("guardian_name", "text"),
			c("guardian_phone", "text"),
			c("test_score", "decimal"),
			c("status", "enum", {
				...req,
				enum: [
					"SUBMITTED",
					"VERIFIED",
					"TESTED",
					"ACCEPTED",
					"REJECTED",
					"ENROLLED",
				],
				default: "'SUBMITTED'",
			}),
			c("note", "text"),
			c("form_fee_minor", "money"),
			c("fee_status", "enum", {
				enum: ["FREE", "UNPAID", "PENDING", "PAID", "REJECTED"],
			}),
			c("fee_channel", "enum", { enum: ["CASH", "TRANSFER"] }),
			c("fee_paid_on", "date"),
			c("fee_account_label", "text"),
			c("fee_sender_name", "text"),
			c("fee_reason", "text"),
		],
		true,
	),
	lms_submissions: t(
		"lms_submissions",
		"elearning",
		[
			c("assignment_id", "uuid", { ...req, ref: "lms_assignments" }),
			c("student_id", "uuid", { ...req, ref: "mod_students" }),
			c("submitted_at", "datetime"),
			c("answer_text", "text"),
			c("file_key", "text"),
			c("score", "decimal"),
			c("feedback", "text"),
			c("status", "enum", {
				...req,
				enum: ["ASSIGNED", "SUBMITTED", "LATE", "GRADED"],
				default: "'ASSIGNED'",
			}),
		],
		true,
	),
};

/** Kolom target pada tabel yang sudah ada + enum status yang belum punya CHECK. */
export const TARGET_COLUMNS: Record<string, ExtColumnDef[]> = {
	// Sent along by the list of transfers; the bill holds them.
	mod_payment_confirmations: [
		c("student_id", "uuid", { ref: "mod_students", target: false }),
	],
	mod_students: [
		c("nisn", "text", tgt),
		c("nis", "text", tgt),
		c("gender", "enum", { ...tgt, enum: ["L", "P"] }),
		c("birth_place", "text", tgt),
		c("religion", "enum", {
			...tgt,
			enum: ["ISLAM", "KRISTEN", "KATOLIK", "HINDU", "BUDDHA", "KONGHUCU"],
		}),
		c("address", "text", tgt),
		c("study_group_id", "uuid", { ...tgt, ref: "edu_study_groups" }),
		c("enrolled_on", "date", tgt),
		c("enrollment_verified_at", "datetime", tgt),
		c("enrollment_verified_by", "uuid", { ...tgt, ref: "core_users" }),
	],
	core_notifications: [c("role_code", "text", tgt)],
	mod_employees: [
		c("gender", "enum", { ...req, enum: ["L", "P"] }),
		c("nip", "text", tgt),
		c("nuptk", "text", tgt),
		c("employment_type", "enum", {
			...tgt,
			enum: ["PNS", "PPPK", "GTY", "GTT", "HONORER"],
		}),
		c("phone", "text", tgt),
		c("email", "text", tgt),
	],
	mod_approval_requests: [
		c("feature_key", "text", tgt),
		c("action", "enum", { ...tgt, enum: ["create", "edit", "delete"] }),
		c("payload", "json", tgt),
		c("title", "text", tgt),
	],
	mod_attendance: [
		c("check_out", "datetime", tgt),
		c("note", "text", tgt),
		c("schedule_id", "uuid", { ...tgt, ref: "edu_schedules" }),
	],
	mod_invoices: [c("title", "text", tgt), c("due_on", "date", tgt)],
	mod_journals: [c("journal_date", "date", tgt)],
	mod_appraisal_cycles: [
		c("status", "enum", {
			...tgt,
			enum: ["OPEN", "CLOSED"],
			default: "'OPEN'",
		}),
	],
	mod_appraisals: [
		c("status", "enum", {
			...tgt,
			enum: ["DRAFT", "SUBMITTED", "FINAL"],
			default: "'DRAFT'",
		}),
	],
	mod_pos_sales: [
		c("status", "enum", {
			...tgt,
			enum: ["COMPLETED", "VOIDED"],
			default: "'COMPLETED'",
		}),
	],
	mod_letters: [
		c("status", "enum", {
			...tgt,
			enum: ["DRAFT", "PENDING", "APPROVED", "SIGNED", "REVOKED"],
			default: "'DRAFT'",
		}),
	],
	mod_asset_loans: [
		c("status", "enum", {
			...tgt,
			enum: ["LOANED", "RETURNED", "OVERDUE"],
			default: "'LOANED'",
		}),
	],
	lib_circulations: [
		c("status", "enum", {
			...tgt,
			enum: ["LOANED", "RETURNED", "OVERDUE"],
			default: "'LOANED'",
		}),
	],
	edu_dorm_placements: [
		c("status", "enum", {
			...tgt,
			enum: ["ACTIVE", "ENDED"],
			default: "'ACTIVE'",
		}),
	],
	ind_pkl_daily_journals: [
		c("status", "enum", {
			...tgt,
			enum: ["PENDING", "VALIDATED"],
			default: "'PENDING'",
		}),
	],
};

/** Enum untuk kolom status yang sudah ada tetapi belum punya CHECK di database. */
export const STATUS_ENUMS: Record<
	string,
	{ column: string; values: string[] }
> = {
	mod_students: {
		column: "status",
		values: [
			"ACTIVE",
			"ON_LEAVE",
			"TRANSFERRED_OUT",
			"GRADUATED",
			"DROPPED_OUT",
		],
	},
	mod_employees: {
		column: "status",
		values: [
			"PENDING_SK",
			"ACTIVE",
			"REJECTED_SK",
			"INACTIVE",
			"RETIRED",
			"TERMINATED",
		],
	},
	mod_attendance: {
		column: "status",
		values: ["PRESENT", "LATE", "PERMIT", "SICK", "ABSENT", "LEAVE"],
	},
	mod_journals: { column: "status", values: ["DRAFT", "POSTED"] },
	mod_sign_documents: { column: "status", values: ["SEALED", "REVOKED"] },
};

export const EXTRA_ENUM_LABELS: Record<string, string> = {
	DOMISILI: "Domisili",
	PRESTASI: "Prestasi",
	AFIRMASI: "Afirmasi",
	MUTASI: "Perpindahan tugas orang tua",
	REGULER: "Reguler",
	VERIFIED: "Terverifikasi",
	TESTED: "Sudah tes",
	ENROLLED: "Daftar ulang",
	ISLAM: "Islam",
	KRISTEN: "Kristen",
	KATOLIK: "Katolik",
	HINDU: "Hindu",
	BUDDHA: "Buddha",
	KONGHUCU: "Konghucu",
	PNS: "PNS",
	PPPK: "PPPK",
	GTY: "Guru tetap yayasan",
	GTT: "Guru tidak tetap",
	HONORER: "Honorer",
	AYAH: "Ayah",
	IBU: "Ibu",
	WALI: "Wali",
	FORMAL: "Formal",
	PESANTREN: "Pesantren",
	DINIYAH: "Madrasah diniyah",
	NON_FORMAL: "Non-formal / kursus",
	HIGHER_ED: "Perguruan tinggi",
	STANDALONE: "Mandiri",
	MANAGED: "Dikelola yayasan",
	MASEHI: "Masehi",
	HIJRI: "Hijriah",
	VOIDED: "Dibatalkan",
	ENDED: "Berakhir",
	OVERDUE: "Terlambat",
	VALIDATED: "Divalidasi",
	SIGNED: "Ditandatangani",
	INFO: "Info",
	ACTION: "Perlu tindakan",
	WARNING: "Peringatan",
	SEMUA: "Semua",
	GURU: "Guru",
	SISWA: "Siswa",
	admin: "Admin",
	guru: "Guru",
	siswa: "Siswa",
	wali: "Wali",
};
