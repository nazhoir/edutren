// Per-row workflow actions for the real UI.
//
// Module configuration only stores tables, not actions: actions are derived from dataset tables
// and real POST routes (`capabilities.ts`). Buttons only show when the endpoint exists, and
// action forms use the same typed fields as the add form (see `form.ts`).
import { type ActiveRole, mayWrite } from "../shared/core/foundationPolicy";
import type { InputKind, Row } from "../shared/core/index";
import { enumLabel } from "../shared/core/index";
import type { ViewConfig } from "../shared/modules/index";
import { readEndpointForTable } from "./adapter";
import { routeAllows } from "./capabilities";

export interface ActionField {
	name: string;
	label: string;
	kind: InputKind;
	required: boolean;
	options?: { value: string; label: string }[];
	ref?: string;
	hint?: string;
	placeholder?: string;
	initial?: (row: Row) => unknown;
}

export interface RowAction {
	table: string;
	/** Segmen terakhir setelah `/{id}/`: `decide`, `status`, `pay`, … */
	key: string;
	label: string;
	/** The action changes the status; shown in the workflow status column. */
	statusAction: boolean;
	tone: "primary" | "danger" | "neutral";
	confirm?: string;
	/** Optional ordered workflow stages shown above the form in ActionDialog. */
	steps?: string[];
	/** Optional link to the dedicated management screen for this row. */
	detailLink?: { label: string; href: (row: Row) => string };
	/** Optional custom success message shown after a non-pending action finishes. */
	successMessage?: string;
	fields: ActionField[];
	/** Source statuses that allow the action; empty = all statuses. */
	from?: string[];
	/** The status column of this table (`status` or `stage`). */
	statusColumn: string;
	/** Hide the action for certain rows (e.g. already active). */
	hideWhen?: (row: Row) => boolean;
}

const STATUS_FIELD: Record<string, string> = {
	pt_theses: "stage",
	mod_applicants: "stage",
};

const statusField = (table: string): string => STATUS_FIELD[table] ?? "status";

/** Status choice field for `…/status` and `…/stage` actions. */
function statusFieldOf(
	name: string,
	label: string,
	options: string[],
	initial?: (row: Row) => unknown,
): ActionField {
	return {
		name,
		label,
		kind: options.length <= 3 ? "radio" : "select",
		required: true,
		options: options.map((value) => ({ value, label: enumLabel(value) })),
		initial,
	};
}

const reason = (label = "Alasan"): ActionField => ({
	name: "reason",
	label,
	kind: "textarea",
	required: true,
});
const note = (label = "Catatan"): ActionField => ({
	name: "note",
	label,
	kind: "textarea",
	required: false,
});
const money = (name = "amount_minor", label = "Jumlah"): ActionField => ({
	name,
	label,
	kind: "money",
	required: true,
});
const decision = (): ActionField => ({
	name: "decision",
	label: "Keputusan",
	kind: "radio",
	required: true,
	options: [
		{ value: "APPROVED", label: "Setujui" },
		{ value: "REJECTED", label: "Tolak" },
	],
});

/**
 * Actions per table. Labels & fields follow the handlers' real DTOs; `from` follows the flow rules
 * the module writes. Actions without inputs still have a confirmation so they are not pressed by accident.
 */
const ACTIONS: Record<string, RowAction[]> = {
	// --- tiered approvals
	mod_approval_requests: [
		{
			table: "mod_approval_requests",
			key: "decide",
			label: "Putuskan",
			statusAction: true,
			tone: "primary",
			from: ["PENDING", "REVISION_REQUESTED"],
			statusColumn: "status",
			fields: [decision(), note()],
		},
		{
			table: "mod_approval_requests",
			key: "cancel",
			label: "Batalkan pengajuan",
			statusAction: true,
			tone: "danger",
			from: ["PENDING", "REVISION_REQUESTED"],
			confirm: "Pengajuan akan dibatalkan dan tidak dapat dilanjutkan.",
			statusColumn: "status",
			fields: [reason("Alasan pembatalan")],
		},
		{
			table: "mod_approval_requests",
			key: "resubmit",
			label: "Ajukan ulang",
			statusAction: true,
			tone: "primary",
			from: ["REVISION_REQUESTED", "REJECTED"],
			statusColumn: "status",
			fields: [note("Perbaikan yang dilakukan")],
		},
	],
	mod_leave_requests: [
		{
			table: "mod_leave_requests",
			key: "decide",
			label: "Putuskan",
			statusAction: true,
			tone: "primary",
			from: ["PENDING"],
			statusColumn: "status",
			fields: [decision(), note()],
		},
	],
	// --- invoices & finance
	mod_invoices: [
		{
			table: "mod_invoices",
			key: "pay",
			label: "Catat pembayaran",
			statusAction: true,
			tone: "primary",
			from: ["UNPAID", "PARTIAL"],
			statusColumn: "status",
			fields: [
				{
					name: "channel",
					label: "Kanal",
					kind: "select",
					required: true,
					options: [
						{ value: "CASH", label: "Tunai" },
						{ value: "TRANSFER", label: "Transfer bank" },
						{ value: "QRIS", label: "QRIS" },
						{ value: "WALLET", label: "Dompet siswa" },
					],
				},
				money("amount_minor", "Nominal dibayar"),
				{
					name: "reference",
					label: "Referensi",
					kind: "text",
					required: false,
					placeholder: "No. transaksi / bukti",
				},
			],
		},
		{
			table: "mod_invoices",
			key: "void",
			label: "Batalkan tagihan",
			statusAction: true,
			tone: "danger",
			from: ["UNPAID", "PARTIAL"],
			confirm:
				"Tagihan dibatalkan dan tidak dapat ditagih lagi. Tagihan yang sudah dibayar harus dikoreksi lewat credit note.",
			statusColumn: "status",
			fields: [reason("Alasan pembatalan")],
		},
		{
			table: "mod_invoices",
			key: "credit-notes",
			label: "Koreksi (credit note)",
			statusAction: false,
			tone: "neutral",
			from: ["PAID", "PARTIAL"],
			statusColumn: "status",
			fields: [
				money("amount_minor", "Nominal koreksi"),
				reason("Alasan koreksi"),
			],
		},
	],
	mod_expense_claims: [
		{
			table: "mod_expense_claims",
			key: "pay",
			label: "Bayar klaim",
			statusAction: true,
			tone: "primary",
			from: ["APPROVED"],
			statusColumn: "status",
			fields: [],
		},
	],
	mod_journals: [
		{
			table: "mod_journals",
			key: "reverse",
			label: "Balik jurnal",
			statusAction: true,
			tone: "danger",
			from: ["POSTED"],
			confirm:
				"Jurnal pembalik dibuat dengan nilai berlawanan; jurnal asal tetap tersimpan.",
			statusColumn: "status",
			fields: [],
		},
	],
	mod_wallets: [
		{
			table: "mod_wallets",
			key: "topup",
			label: "Isi saldo",
			statusAction: false,
			tone: "primary",
			from: ["ACTIVE"],
			statusColumn: "status",
			fields: [money()],
		},
		{
			table: "mod_wallets",
			key: "debit",
			label: "Debit saldo",
			statusAction: false,
			tone: "danger",
			from: ["ACTIVE"],
			statusColumn: "status",
			fields: [
				money(),
				{ name: "pin", label: "PIN dompet", kind: "password", required: false },
			],
		},
		{
			table: "mod_wallets",
			key: "internal-transfer",
			label: "Pindah dana",
			statusAction: false,
			tone: "neutral",
			from: ["ACTIVE"],
			statusColumn: "status",
			fields: [
				{
					name: "savings_id",
					label: "ID kantong tabungan",
					kind: "text",
					required: true,
					placeholder: "UUID kantong tabungan",
					hint: "Salin ID kantong tabungan yang didapat saat membuka tabungan pada dompet ini.",
				},
				{
					name: "direction",
					label: "Arah pemindahan",
					kind: "radio",
					required: true,
					options: [
						{ value: "TO_SAVINGS", label: "Ke tabungan" },
						{ value: "TO_SPENDING", label: "Ke dompet utama" },
					],
					initial: () => "TO_SAVINGS",
				},
				money("amount_minor", "Jumlah"),
			],
		},
		{
			table: "mod_wallets",
			key: "pin",
			label: "Setel PIN",
			statusAction: false,
			tone: "neutral",
			from: ["ACTIVE"],
			statusColumn: "status",
			fields: [
				{
					name: "pin",
					label: "PIN baru",
					kind: "password",
					required: true,
					hint: "6 angka; hanya pengguna yang berhak.",
				},
			],
		},
		{
			table: "mod_wallets",
			key: "savings",
			label: "Buka tabungan",
			statusAction: false,
			tone: "neutral",
			from: ["ACTIVE"],
			statusColumn: "status",
			fields: [
				{ name: "name", label: "Nama tabungan", kind: "text", required: true },
				money("target_minor", "Target"),
			],
		},
		{
			table: "mod_wallets",
			key: "auto-debit",
			label: "Auto-debit tagihan",
			statusAction: false,
			tone: "neutral",
			from: ["ACTIVE"],
			statusColumn: "status",
			fields: [
				{
					name: "invoice_id",
					label: "Tagihan",
					kind: "entity",
					ref: "mod_invoices",
					required: true,
				},
			],
		},
	],
	mod_inventory_items: [
		{
			table: "mod_inventory_items",
			key: "adjust",
			label: "Sesuaikan stok",
			statusAction: false,
			tone: "neutral",
			statusColumn: "status",
			fields: [
				{
					name: "quantity_delta",
					label: "Perubahan jumlah",
					kind: "number",
					required: true,
					hint: "Positif menambah, negatif mengurangi.",
				},
			],
		},
	],
	// --- simple status flows (request statuses validated by the handler)
	edu_leave_permits: [
		{
			table: "edu_leave_permits",
			key: "status",
			label: "Ubah status izin",
			statusAction: true,
			tone: "primary",
			from: ["REQUESTED"],
			statusColumn: "status",
			fields: [
				statusFieldOf("status", "Status", ["APPROVED", "REJECTED", "RETURNED"]),
			],
		},
	],
	edu_dorm_placements: [
		{
			table: "edu_dorm_placements",
			key: "checkout",
			label: "Check-out asrama",
			statusAction: true,
			tone: "danger",
			from: ["ACTIVE"],
			confirm: "Santri keluar dari asrama pada tanggal hari ini.",
			statusColumn: "status",
			fields: [],
		},
	],
	saf_discipline_points: [
		{
			table: "saf_discipline_points",
			key: "status",
			label: "Ubah penanganan",
			statusAction: true,
			tone: "primary",
			statusColumn: "status",
			fields: [
				statusFieldOf(
					"status",
					"Status",
					["OPEN", "PROCESSED", "CLOSED"],
					(row) => row.status,
				),
				{
					name: "sanction",
					label: "Sanksi atau takzir",
					kind: "textarea",
					required: false,
					initial: (row) => row.sanction ?? "",
				},
			],
		},
		{
			table: "saf_discipline_points",
			key: "refer",
			label: "Rujuk ke BK",
			statusAction: false,
			tone: "neutral",
			confirm:
				"Catatan ini dikirim ke Bimbingan Konseling sebagai sesi baru. Satu catatan hanya bisa dirujuk sekali.",
			statusColumn: "status",
			fields: [],
			hideWhen: (row) => Boolean(row.referred_at),
		},
	],
	bk_sessions: [
		{
			table: "bk_sessions",
			key: "status",
			label: "Ubah status sesi",
			statusAction: true,
			tone: "primary",
			statusColumn: "status",
			fields: [
				statusFieldOf("status", "Status", [
					"REQUESTED",
					"SCHEDULED",
					"DONE",
					"CANCELLED",
				]),
			],
		},
	],
	bk_cases: [
		{
			table: "bk_cases",
			key: "access",
			label: "Beri akses berkas",
			statusAction: false,
			tone: "neutral",
			statusColumn: "status",
			fields: [
				{
					name: "user_id",
					label: "Pengguna",
					kind: "text",
					required: true,
					hint: "ID pengguna yang diberi akses berkas kasus.",
				},
				{
					name: "expires_at",
					label: "Berlaku sampai",
					kind: "date",
					required: false,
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
				{
					name: "mode",
					label: "Mode ujian",
					kind: "radio",
					required: true,
					options: [
						{ value: "ONLINE", label: "Daring (Online)" },
						{ value: "LAN_SYNC", label: "LAN Sync" },
					],
					initial: () => "ONLINE",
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
			fields: [
				{
					name: "question_type",
					label: "Jenis soal",
					kind: "select",
					required: true,
					options: [
						{ value: "SINGLE_CHOICE", label: "Pilihan ganda tunggal" },
						{ value: "MULTIPLE_CHOICE", label: "Pilihan ganda jamak" },
						{ value: "MATCHING", label: "Menjodohkan" },
						{ value: "SHORT_ANSWER", label: "Isian singkat" },
						{ value: "ESSAY", label: "Esai" },
					],
					initial: () => "SINGLE_CHOICE",
				},
				{
					name: "media_key",
					label: "Kunci media",
					kind: "text",
					required: false,
					hint: "Opsional bila soal menyertakan lampiran media.",
				},
				{
					name: "prompt",
					label: "Pertanyaan",
					kind: "textarea",
					required: true,
					placeholder: "Tulis teks pertanyaan...",
				},
				{
					name: "options",
					label: "Pilihan jawaban (JSON)",
					kind: "json",
					required: false,
					hint: "Opsional untuk esai/isian singkat. Format array/objek JSON.",
					initial: () => [],
				},
				{
					name: "answer_key",
					label: "Kunci jawaban (JSON)",
					kind: "json",
					required: false,
					hint: "Format objek/array JSON kunci jawaban.",
					initial: () => ({}),
				},
			],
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
	cur_teaching_modules: [
		{
			table: "cur_teaching_modules",
			key: "submit",
			label: "Ajukan modul",
			statusAction: true,
			tone: "primary",
			from: ["DRAFT"],
			statusColumn: "status",
			fields: [],
		},
		{
			table: "cur_teaching_modules",
			key: "approve",
			label: "Setujui modul",
			statusAction: true,
			tone: "primary",
			from: ["SUBMITTED"],
			statusColumn: "status",
			fields: [],
		},
		{
			table: "cur_teaching_modules",
			key: "publish",
			label: "Terbitkan modul",
			statusAction: true,
			tone: "primary",
			from: ["APPROVED"],
			statusColumn: "status",
			fields: [
				{
					name: "course_id",
					label: "Kelas e-learning",
					kind: "entity",
					ref: "lms_courses",
					required: true,
				},
			],
		},
	],
	edu_academic_years: [
		{
			table: "edu_academic_years",
			key: "activate",
			label: "Aktifkan tahun ajaran",
			statusAction: true,
			tone: "primary",
			from: ["PLANNED", "ARCHIVED"],
			confirm:
				"Tahun ajaran aktif sebelumnya diarsipkan dan semester aktif milik tahun lain dinonaktifkan.",
			statusColumn: "status",
			fields: [],
		},
	],
	edu_academic_periods: [
		{
			table: "edu_academic_periods",
			key: "activate",
			label: "Aktifkan semester",
			statusAction: false,
			tone: "primary",
			confirm:
				"Semester aktif sebelumnya dinonaktifkan dan tahun ajarannya ikut menjadi aktif; seluruh layar akademik pindah ke semester ini.",
			statusColumn: "is_active",
			hideWhen: (row) => row.is_active === true,
			fields: [],
		},
	],
	hr_transfers: [
		{
			table: "hr_transfers",
			key: "status",
			label: "Ubah status mutasi",
			statusAction: true,
			tone: "primary",
			statusColumn: "status",
			fields: [
				statusFieldOf("status", "Status", ["APPROVED", "REJECTED", "DONE"]),
			],
		},
	],
	stu_transfers: [
		{
			table: "stu_transfers",
			key: "status",
			label: "Ubah status mutasi",
			statusAction: true,
			tone: "primary",
			statusColumn: "status",
			fields: [
				statusFieldOf("status", "Status", ["APPROVED", "REJECTED", "DONE"]),
			],
		},
	],
	jrn_submissions: [
		{
			table: "jrn_submissions",
			key: "status",
			label: "Ubah status naskah",
			statusAction: true,
			tone: "primary",
			statusColumn: "status",
			fields: [
				statusFieldOf("status", "Status", [
					"SUBMITTED",
					"UNDER_REVIEW",
					"ACCEPTED",
					"REJECTED",
					"PUBLISHED",
				]),
			],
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
					initial: () => new Date().toISOString().slice(0, 10),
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
	lppm_grants: [
		{
			table: "lppm_grants",
			key: "status",
			label: "Ubah status hibah",
			statusAction: true,
			tone: "primary",
			statusColumn: "status",
			fields: [
				statusFieldOf("status", "Status", [
					"PROPOSED",
					"REVIEWED",
					"APPROVED",
					"CONTRACTED",
					"MONEV",
					"CLOSED",
					"REJECTED",
				]),
				note("Catatan peninjau"),
			],
		},
	],
	lppm_campus_activities: [
		{
			table: "lppm_campus_activities",
			key: "status",
			label: "Ubah status kegiatan",
			statusAction: true,
			tone: "primary",
			statusColumn: "status",
			fields: [
				statusFieldOf("status", "Status", ["PROPOSED", "APPROVED", "DONE"]),
			],
		},
	],
	mod_applicants: [
		{
			table: "mod_applicants",
			key: "stage",
			label: "Pindahkan tahap",
			statusAction: true,
			tone: "primary",
			statusColumn: "stage",
			fields: [
				statusFieldOf("stage", "Tahap", [
					"APPLIED",
					"SCREENING",
					"INTERVIEW",
					"OFFER",
					"HIRED",
					"REJECTED",
				]),
			],
		},
		{
			table: "mod_applicants",
			key: "convert",
			label: "Jadikan pegawai",
			statusAction: true,
			tone: "primary",
			from: ["HIRED"],
			confirm:
				"Data pelamar dikonversi menjadi pegawai aktif; NIK wajib sudah terisi.",
			statusColumn: "stage",
			fields: [],
		},
	],
	mod_assets: [
		{
			table: "mod_assets",
			key: "loans",
			label: "Catat peminjaman",
			statusAction: false,
			tone: "neutral",
			statusColumn: "status",
			fields: [
				{
					name: "borrower",
					label: "Peminjam",
					kind: "text",
					required: true,
					placeholder: "Nama pegawai atau unit peminjam",
				},
				{
					name: "due_at",
					label: "Jatuh tempo kembali",
					kind: "date",
					required: true,
					hint: "Wajib diisi (format YYYY-MM-DD).",
				},
			],
		},
		{
			table: "mod_assets",
			key: "tickets",
			label: "Buat tiket kerusakan",
			statusAction: false,
			tone: "neutral",
			statusColumn: "status",
			fields: [
				{
					name: "note",
					label: "Catatan kerusakan",
					kind: "textarea",
					required: true,
					placeholder: "Jelaskan kondisi atau lokasi kerusakan aset...",
				},
			],
		},
	],
	mod_employees: [
		{
			table: "mod_employees",
			key: "sk",
			label: "Catat Draf SK",
			statusAction: false,
			tone: "neutral",
			statusColumn: "status",
			steps: [
				"Catat draf SK: lengkapi tujuan, jenis, penerbit, dan judul SK. Nomor dan tanggal penetapan boleh diisi sekarang atau dilengkapi nanti.",
				"Persetujuan (bila berlaku): aktifkan opsi pengajuan persetujuan jika ruang kerja memerlukan tinjauan. Pada mode tata kelola MANAGED, SK Pengangkatan, Promosi, dan Pemberhentian otomatis masuk antrean persetujuan.",
				"Terbitkan SK: buka detail pegawai pada tab SK untuk melampirkan berkas, melengkapi nomor dan tanggal penetapan, lalu klik Terbitkan.",
			],
			detailLink: {
				label: "Buka detail & tab SK pegawai",
				href: (row) => `/employees/${encodeURIComponent(String(row.id ?? ""))}`,
			},
			successMessage:
				"Draf SK tersimpan. Buka halaman detail pegawai (tab SK) untuk melengkapi nomor/tanggal penetapan, mengunggah berkas, lalu menerbitkan SK.",
			fields: [
				{
					name: "purpose",
					label: "Tujuan SK",
					kind: "select",
					required: true,
					options: [
						{ value: "APPOINTMENT", label: "Pengangkatan" },
						{ value: "ASSIGNMENT", label: "Penugasan" },
						{ value: "TRANSFER", label: "Mutasi" },
						{ value: "PROMOTION", label: "Promosi" },
						{ value: "TERMINATION", label: "Pemberhentian" },
						{ value: "OTHER", label: "Lainnya" },
					],
					initial: () => "ASSIGNMENT",
				},
				{
					name: "decree_kind",
					label: "Jenis SK",
					kind: "select",
					required: true,
					options: [
						{ value: "SK_YAYASAN", label: "SK Yayasan" },
						{ value: "SK_LEMBAGA", label: "SK Lembaga" },
						{ value: "SK_PNS", label: "SK PNS" },
						{ value: "SK_KEMENAG", label: "SK Kemenag" },
						{ value: "SK_DINAS", label: "SK Dinas" },
						{ value: "SK_PT", label: "SK Perguruan Tinggi" },
						{ value: "LAINNYA", label: "Lainnya" },
					],
					initial: () => "SK_YAYASAN",
				},
				{
					name: "issuer_type",
					label: "Penerbit SK",
					kind: "select",
					required: true,
					options: [
						{ value: "FOUNDATION", label: "Yayasan" },
						{ value: "INSTITUTION", label: "Lembaga" },
						{ value: "EXTERNAL", label: "Instansi eksternal" },
					],
					initial: () => "FOUNDATION",
				},
				{
					name: "issuer_name",
					label: "Nama instansi penerbit",
					kind: "text",
					required: false,
					placeholder: "Contoh: Dinas Pendidikan Kab. Bandung",
					hint: "Wajib diisi jika penerbit adalah Instansi eksternal.",
				},
				{
					name: "title",
					label: "Judul SK",
					kind: "text",
					required: true,
					placeholder: "Contoh: SK Pengangkatan Guru Tetap 2026",
				},
				{
					name: "number",
					label: "Nomor SK",
					kind: "text",
					required: false,
					placeholder: "Contoh: 001/SK/YYS/2026",
					hint: "Boleh dikosongkan saat draf, wajib sebelum SK diterbitkan.",
				},
				{
					name: "issued_on",
					label: "Tanggal penetapan SK",
					kind: "date",
					required: false,
					hint: "Boleh dikosongkan saat draf, wajib sebelum SK diterbitkan.",
				},
				{
					name: "effective_on",
					label: "Berlaku sejak",
					kind: "date",
					required: false,
				},
				{
					name: "ends_on",
					label: "Berakhir",
					kind: "date",
					required: false,
					hint: "Kosongkan bila berlaku seterusnya.",
				},
				{
					name: "notes",
					label: "Catatan",
					kind: "textarea",
					required: false,
					placeholder: "Catatan tambahan (opsional).",
				},
				{
					name: "submit_for_approval",
					label: "Ajukan persetujuan setelah dicatat",
					kind: "switch",
					required: false,
					hint: "Bila aktif dan ruang kerja memakai mode MANAGED untuk SK Pengangkatan/Promosi/Pemberhentian, draf langsung dikirim ke antrean persetujuan.",
				},
			],
		},
		{
			table: "mod_employees",
			key: "status",
			label: "Ubah status",
			statusAction: true,
			tone: "neutral",
			from: ["ACTIVE", "INACTIVE"],
			statusColumn: "status",
			fields: [
				statusFieldOf(
					"status",
					"Status baru",
					["ACTIVE", "INACTIVE", "RETIRED", "TERMINATED"],
					(row) => (row.status === "INACTIVE" ? "ACTIVE" : "INACTIVE"),
				),
				{
					name: "reason",
					label: "Alasan / keterangan",
					kind: "textarea",
					required: false,
					hint: "Pegawai tidak dihapus; status menggantikan hapus.",
				},
			],
		},
	],
	mod_students: [
		{
			table: "mod_students",
			key: "status",
			label: "Ubah status",
			statusAction: true,
			tone: "neutral",
			from: ["ACTIVE", "ON_LEAVE"],
			statusColumn: "status",
			fields: [
				statusFieldOf(
					"status",
					"Status baru",
					["ACTIVE", "ON_LEAVE", "TRANSFERRED_OUT", "GRADUATED", "DROPPED_OUT"],
					(row) => (row.status === "ON_LEAVE" ? "ACTIVE" : "ON_LEAVE"),
				),
				{
					name: "effective_on",
					label: "Tanggal berlaku",
					kind: "date",
					required: false,
					hint: "Kosongkan untuk hari ini.",
				},
				{
					name: "reason",
					label: "Alasan / tujuan",
					kind: "textarea",
					required: false,
					hint: "Wajib untuk mutasi keluar atau keluar.",
				},
			],
		},
	],
	mod_id_cards: [
		{
			table: "mod_id_cards",
			key: "revoke",
			label: "Cabut kartu",
			statusAction: true,
			tone: "danger",
			from: ["ACTIVE"],
			confirm: "Kartu tidak dapat dipakai lagi untuk absensi maupun dompet.",
			statusColumn: "status",
			fields: [reason("Alasan pencabutan")],
		},
	],
	mod_letters: [
		{
			table: "mod_letters",
			key: "sign",
			label: "Tandatangani surat",
			statusAction: true,
			tone: "primary",
			from: ["APPROVED"],
			confirm:
				"Untuk surat satu penanda tangan atau giliran aktif Anda. Bila surat melibatkan beberapa penanda tangan, gunakan tombol Ajukan TTD di Studio Surat.",
			statusColumn: "status",
			fields: [],
		},
	],
	ltr_dispositions: [
		{
			table: "ltr_dispositions",
			key: "status",
			label: "Perbarui status",
			statusAction: true,
			tone: "primary",
			from: ["SENT", "READ"],
			statusColumn: "status",
			fields: [
				statusFieldOf("status", "Status baru", ["READ", "DONE"], (r) =>
					r.status === "SENT" ? "READ" : "DONE",
				),
				{
					name: "response",
					label: "Tanggapan / hasil tindak lanjut",
					kind: "textarea",
					required: false,
					placeholder: "Ringkas hasil tindak lanjut bila menyelesaikan disposisi",
				},
			],
		},
	],
	mod_sign_documents: [
		{
			table: "mod_sign_documents",
			key: "revoke",
			label: "Cabut tanda tangan",
			statusAction: true,
			tone: "danger",
			from: ["SEALED"],
			confirm: "Dokumen yang sudah dicabut tidak dapat diverifikasi lagi.",
			statusColumn: "status",
			fields: [reason("Alasan pencabutan")],
		},
	],
	pddikti_sync_jobs: [
		{
			table: "pddikti_sync_jobs",
			key: "dispatch",
			label: "Jalankan sinkronisasi",
			statusAction: true,
			tone: "primary",
			from: ["QUEUED", "FAILED"],
			statusColumn: "status",
			fields: [],
		},
	],
	pt_krs_entries: [
		{
			table: "pt_krs_entries",
			key: "status",
			label: "Ubah status KRS",
			statusAction: true,
			tone: "primary",
			statusColumn: "status",
			fields: [
				statusFieldOf("status", "Status", [
					"DRAFT",
					"SUBMITTED",
					"APPROVED",
					"REJECTED",
				]),
			],
		},
	],
	pt_mbkm_rpl_conversions: [
		{
			table: "pt_mbkm_rpl_conversions",
			key: "status",
			label: "Ubah status MBKM",
			statusAction: true,
			tone: "primary",
			statusColumn: "status",
			fields: [
				statusFieldOf("status", "Status", ["PROPOSED", "APPROVED", "REJECTED"]),
			],
		},
	],
	pt_theses: [
		{
			table: "pt_theses",
			key: "stage",
			label: "Pindahkan tahap",
			statusAction: true,
			tone: "primary",
			statusColumn: "stage",
			fields: [
				statusFieldOf("stage", "Tahap", [
					"PROPOSAL",
					"SEMINAR",
					"DEFENSE",
					"REVISION",
					"GRADUATED",
				]),
			],
		},
	],
	qa_ami_cycles: [
		{
			table: "qa_ami_cycles",
			key: "status",
			label: "Ubah status siklus",
			statusAction: true,
			tone: "primary",
			statusColumn: "status",
			fields: [
				statusFieldOf("status", "Status", ["PLANNED", "RUNNING", "CLOSED"]),
			],
		},
	],
	qa_ami_findings: [
		{
			table: "qa_ami_findings",
			key: "status",
			label: "Ubah status temuan",
			statusAction: true,
			tone: "primary",
			statusColumn: "status",
			fields: [
				statusFieldOf("status", "Status", ["OPEN", "IN_PROGRESS", "CLOSED"]),
			],
		},
	],
	qa_spme_accreditations: [
		{
			table: "qa_spme_accreditations",
			key: "status",
			label: "Ubah status akreditasi",
			statusAction: true,
			tone: "primary",
			statusColumn: "status",
			fields: [
				statusFieldOf("status", "Status", ["DRAFT", "SUBMITTED", "ASSESSED"]),
			],
		},
	],
	repo_items: [
		{
			table: "repo_items",
			key: "status",
			label: "Ubah status karya",
			statusAction: true,
			tone: "primary",
			statusColumn: "status",
			fields: [
				statusFieldOf("status", "Status", ["DRAFT", "PUBLISHED", "WITHDRAWN"]),
			],
		},
	],
	// --- 63 modules: new modules
	alm_posts: [
		{
			table: "alm_posts",
			key: "status",
			label: "Ubah status kiriman",
			statusAction: true,
			tone: "primary",
			statusColumn: "status",
			fields: [
				statusFieldOf("status", "Status", ["DRAFT", "PUBLISHED", "CLOSED"]),
			],
		},
	],
	ins_plans: [
		{
			table: "ins_plans",
			key: "status",
			label: "Ubah status rencana",
			statusAction: true,
			tone: "primary",
			from: ["ACTIVE"],
			statusColumn: "status",
			fields: [statusFieldOf("status", "Status", ["ACTIVE", "CANCELLED"])],
		},
	],
	ins_schedules: [
		{
			table: "ins_schedules",
			key: "pay",
			label: "Catat bayar angsuran",
			statusAction: false,
			tone: "primary",
			statusColumn: "status",
			fields: [money("amount_minor", "Jumlah dibayar")],
		},
	],
	zis_programs: [
		{
			table: "zis_programs",
			key: "status",
			label: "Ubah status program",
			statusAction: true,
			tone: "primary",
			statusColumn: "status",
			fields: [statusFieldOf("status", "Status", ["ACTIVE", "CLOSED"])],
		},
	],
	kop_loans: [
		{
			table: "kop_loans",
			key: "pay",
			label: "Bayar angsuran pinjaman",
			statusAction: false,
			tone: "primary",
			from: ["ACTIVE"],
			statusColumn: "status",
			fields: [money("amount_minor", "Jumlah dibayar")],
		},
	],
	shp_orders: [
		{
			table: "shp_orders",
			key: "status",
			label: "Ubah status pesanan",
			statusAction: true,
			tone: "primary",
			from: ["PENDING", "READY"],
			statusColumn: "status",
			fields: [
				statusFieldOf("status", "Status", ["READY", "DELIVERED", "CANCELLED"]),
			],
		},
	],
	gst_bookings: [
		{
			table: "gst_bookings",
			key: "status",
			label: "Ubah status pemesanan",
			statusAction: true,
			tone: "primary",
			from: ["BOOKED", "CHECKED_IN"],
			statusColumn: "status",
			fields: [
				statusFieldOf("status", "Status", [
					"CHECKED_IN",
					"CHECKED_OUT",
					"CANCELLED",
				]),
			],
		},
	],
	ksk_devices: [
		{
			table: "ksk_devices",
			key: "status",
			label: "Ubah status perangkat",
			statusAction: true,
			tone: "primary",
			statusColumn: "status",
			fields: [statusFieldOf("status", "Status", ["ACTIVE", "INACTIVE"])],
		},
		{
			table: "ksk_devices",
			key: "code",
			label: "Ganti kode pasangan",
			statusAction: false,
			tone: "neutral",
			confirm:
				"Kode lama langsung tidak berlaku; perangkat perlu dipasangkan ulang.",
			statusColumn: "status",
			fields: [],
		},
	],
	fo_visitors: [
		{
			table: "fo_visitors",
			key: "checkout",
			label: "Catat pulang",
			statusAction: true,
			tone: "primary",
			from: ["IN"],
			confirm: "Tamu dicatat sudah pulang.",
			statusColumn: "status",
			fields: [],
		},
	],
	oapi_webhooks: [
		{
			table: "oapi_webhooks",
			key: "status",
			label: "Ubah status webhook",
			statusAction: true,
			tone: "primary",
			statusColumn: "status",
			fields: [statusFieldOf("status", "Status", ["ACTIVE", "PAUSED"])],
		},
		{
			table: "oapi_webhooks",
			key: "test",
			label: "Kirim uji",
			statusAction: false,
			tone: "neutral",
			from: ["ACTIVE"],
			confirm: "Kiriman uji masuk antrean pengiriman.",
			statusColumn: "status",
			fields: [],
		},
	],
	saf_evote_elections: [
		{
			table: "saf_evote_elections",
			key: "status",
			label: "Ubah status pemilihan",
			statusAction: true,
			tone: "primary",
			statusColumn: "status",
			fields: [
				statusFieldOf("status", "Status", [
					"DRAFT",
					"OPEN",
					"CLOSED",
					"PUBLISHED",
				]),
			],
		},
	],
};

/** Actions for a table, filtered to endpoints that really exist. */
export function actionsFor(
	table: string,
	moduleCode?: string,
	role?: ActiveRole | null,
): RowAction[] {
	// Actions always attach to the module's direct route; the generic `/rows` path only
	// provides GET/PATCH/DELETE, so it never has workflow actions.
	const base = readEndpointForTable(table, moduleCode);
	if (!base) return [];
	return (ACTIONS[table] ?? []).filter((action) => {
		const path = `${base}/{id}/${action.key}`;
		return routeAllows(path, "post") && mayWrite(role, moduleCode, "post", path);
	});
}

/**
 * The status column & actions that apply to a row. Actions whose source status does not match are not
 * shown, so buttons the handler would certainly reject are never visible.
 */
export function actionsForRow(actions: RowAction[], row: Row): RowAction[] {
	return actions.filter((action) => {
		if (action.hideWhen?.(row)) return false;
		if (!action.from?.length || action.statusAction === false) return true;
		const current = row[action.statusColumn];
		return current == null || action.from.includes(String(current));
	});
}

/** The name of the status column that is meaningful for this view. */
export function statusColumnOf(table: string): string {
	return statusField(table);
}

export type { ViewConfig };
