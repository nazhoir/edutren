// Per-row workflow actions for the real UI.
//
// Module configuration only stores tables, not actions: actions are derived from dataset tables
// and real POST routes (`capabilities.ts`). Buttons only show when the endpoint exists, and
// action forms use the same typed fields as the add form (see `form.ts`).
import type { Component } from "svelte";
import { type ActiveRole, mayWrite } from "../shared/core/foundationPolicy";
import type { InputKind, Permission, Row } from "../shared/core/index";
import { enumLabel } from "../shared/core/index";
import { NOT_SCHEDULERS } from "../shared/core/timetableRoles";
import type { ViewConfig } from "../shared/modules/index";
import { readEndpointForTable } from "./adapter";
import { routeAllows, routePermissions } from "./capabilities";
import { cellText } from "./import/values";
import { readCsv } from "./import/xlsx";
import {
	type AnswerDraft,
	answersFor,
	draftOf,
	emptyAnswers,
} from "./question";
import { holds, installed, type Rights } from "./writeAccess";

export interface ActionField {
	name: string;
	label: string;
	kind: InputKind;
	required: boolean;
	options?: { value: string; label: string }[];
	ref?: string;
	/** List to pick from for this row, when it is narrower than the whole target table. */
	endpoint?: (row: Row) => string;
	hint?: string;
	placeholder?: string;
	accept?: string;
	initial?: (row: Row) => unknown;
}

/** Props of an action that brings its own dialog. */
export interface ActionPanelProps {
	row: Row;
	onClose: () => void;
	onDone: (message: string) => void;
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
	/** Turns the filled fields into the request body, or into messages per field. */
	toBody?: (
		values: Record<string, unknown>,
		row: Row,
	) => { body: Record<string, unknown> } | { errors: Record<string, string> };
	/** Source statuses that allow the action; empty = all statuses. */
	from?: string[];
	/** The status column of this table (`status` or `stage`). */
	statusColumn: string;
	/** Hide the action for certain rows; `parent` is the record whose tab lists the row. */
	hideWhen?: (row: Row, parent?: Row) => boolean;
	/** The route, when it is not `POST …/{id}/<key>` on the table's own endpoint. */
	request?: {
		method: "get" | "post" | "patch" | "put" | "delete";
		path: string;
		/** Values for the names in `path`; without it `{id}` is the row itself. */
		params?: (row: Row) => Record<string, unknown>;
	};
	/** Opens this dialog instead of the generated form. */
	dialog?: () => Promise<{ default: Component<ActionPanelProps> }>;
	/** Hidden for roles that may only read the timetable. */
	schedulerOnly?: boolean;
	/** Hidden for roles without this permission, when it differs from saving the row. */
	permission?: Permission | readonly Permission[];
	/** Hidden on this row for this user, e.g. the drawer of another cashier. */
	allowed?: (row: Row, rights: Rights) => boolean;
	/** Table the action writes, when it is not the row's own; hidden while its module is missing. */
	writes?: string;
}

const TYPED_TEXT = new Set(["text", "textarea", "richtext", "password"]);

const isBlank = (value: unknown) =>
	value === null ||
	value === undefined ||
	(typeof value === "string" && !value.trim());

/** Message per required field that is still empty. */
export function missingFields(
	fields: ActionField[],
	values: Record<string, unknown>,
): Record<string, string> {
	return Object.fromEntries(
		fields
			.filter((field) => field.required && isBlank(values[field.name]))
			.map((field) => [field.name, `${field.label} wajib diisi.`]),
	);
}

/** The server reads an empty date, number, or id as `null`, not as an empty text. */
export function actionBody(
	fields: ActionField[],
	values: Record<string, unknown>,
): Record<string, unknown> {
	const typed = new Set(
		fields.filter(({ kind }) => TYPED_TEXT.has(kind)).map(({ name }) => name),
	);
	return Object.fromEntries(
		Object.entries(values).map(([name, value]) => [
			name,
			value === "" && !typed.has(name) ? null : value,
		]),
	);
}

const today = () =>
	new Date(Date.now() + 7 * 3_600_000).toISOString().slice(0, 10);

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
/** Cashiers close their own drawer; the shop manager may help with anyone's. */
const ownDrawer = (row: Row, rights: Rights): boolean =>
	holds(rights, "STORE_MANAGE") || row.cashier_user_id === rights.userId;
/** Cash of a counted drawer that did not go back to buyers since. */
const leftToDeposit = (row: Row): number =>
	Number(row.closing_cash_minor ?? 0) - Number(row.voided_cash_minor ?? 0);
const money = (name = "amount_minor", label = "Jumlah"): ActionField => ({
	name,
	label,
	kind: "money",
	required: true,
});
/** The amounts of a payslip that someone types; the server derives the rest. */
const payslipFields = (stored = false): ActionField[] => {
	const from = (name: string) => (row: Row) => (stored ? row[name] : 0);
	return [
		{ ...money("base_minor", "Gaji pokok"), initial: from("base_minor") },
		{
			name: "teaching_hours",
			label: "Jam mengajar",
			kind: "number",
			required: true,
			initial: from("teaching_hours"),
		},
		{
			name: "substitute_hours",
			label: "Jam menggantikan",
			kind: "number",
			required: true,
			initial: from("substitute_hours"),
		},
	];
};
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

/** The fields of one exam question, empty or filled from the stored question. */
const questionFields = (stored = false): ActionField[] => [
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
		initial: (row) => (stored ? row.question_type : "SINGLE_CHOICE"),
	},
	{
		name: "media_key",
		label: "Gambar atau audio (opsional)",
		kind: "file",
		accept: "image/*,audio/mpeg",
		required: false,
		initial: (row) => (stored ? (row.media_key ?? "") : ""),
	},
	{
		name: "prompt",
		label: "Pertanyaan",
		kind: "textarea",
		required: true,
		initial: (row) => (stored ? row.prompt : ""),
	},
	{
		name: "answers",
		label: "Jawaban",
		kind: "answers",
		required: true,
		initial: (row) => (stored ? draftOf(row) : emptyAnswers()),
	},
];

const questionBody: RowAction["toBody"] = ({ answers, ...rest }) => {
	const prompt = String(rest.prompt ?? "").trim();
	const result = answersFor(
		String(rest.question_type ?? ""),
		answers as AnswerDraft,
	);
	const errors: Record<string, string> = {};
	if (!prompt) errors.prompt = "Pertanyaan wajib diisi.";
	if ("error" in result) errors.answers = result.error;
	if ("error" in result || !prompt) return { errors };
	return { body: { ...rest, prompt, ...result } };
};

const PURCHASE_STATUS = {
	method: "post",
	path: "/api/v1/pos/purchases/{id}/status",
} as const;
const PURCHASE_PAYMENT = {
	method: "post",
	path: "/api/v1/pos/purchases/{id}/payment",
} as const;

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
			from: ["REVISION_REQUESTED"],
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
		{
			table: "mod_invoices",
			key: "receipts",
			label: "Cetak kuitansi",
			statusAction: false,
			tone: "neutral",
			from: ["PARTIAL", "PAID", "CREDITED"],
			statusColumn: "status",
			permission: "FINANCE_READ",
			request: { method: "get", path: "/api/v1/invoicing/{id}/receipts" },
			dialog: () => import("./screens/invoicing/PaymentReceipt.svelte"),
			fields: [],
		},
	],
	mod_invoice_payments: [
		{
			table: "mod_invoice_payments",
			key: "receipt",
			label: "Cetak kuitansi",
			statusAction: false,
			tone: "neutral",
			statusColumn: "status",
			permission: "FINANCE_READ",
			request: { method: "get", path: "/api/v1/invoicing/receipts/{id}" },
			dialog: () => import("./screens/invoicing/PaymentReceipt.svelte"),
			fields: [],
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
					label: "Tabungan",
					kind: "entity",
					ref: "mod_savings",
					endpoint: (row) => `/api/v1/wallet/${String(row.id)}/savings`,
					required: true,
					hint: "Belum ada pilihan? Pakai tombol Buka tabungan lebih dulu.",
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
			key: "limit",
			label: "Batas harian",
			statusAction: false,
			tone: "neutral",
			statusColumn: "status",
			request: { method: "patch", path: "/api/v1/wallet/{id}/limit" },
			fields: [
				{
					...money("daily_limit_minor", "Batas belanja per hari"),
					initial: (row) => row.daily_limit_minor,
					hint: "Isi 0 bila belanja tidak dibatasi.",
				},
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
			key: "mandates",
			label: "Beri mandat auto-debit",
			statusAction: false,
			tone: "neutral",
			from: ["ACTIVE"],
			statusColumn: "status",
			fields: [
				{
					name: "guardian_person_id",
					label: "Wali pemberi mandat",
					kind: "entity",
					ref: "core_persons",
					required: true,
				},
				{
					...money("period_limit_minor", "Batas per bulan"),
					hint: "Tagihan dibayar otomatis dari dompet sampai jumlah ini.",
				},
				{
					name: "expires_at",
					label: "Berlaku sampai",
					kind: "datetime",
					required: false,
				},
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
	mod_payroll_runs: [
		{
			table: "mod_payroll_runs",
			key: "calculate",
			label: "Hitung gaji",
			statusAction: true,
			from: ["DRAFT"],
			tone: "primary",
			statusColumn: "status",
			confirm:
				"Slip dibuat untuk semua pegawai aktif yang belum punya slip di periode ini, dari gaji pokok, jam mengajar, dan tarif yang berlaku.",
			request: {
				method: "post",
				path: "/api/v1/payroll/runs/{id}/calculate",
			},
			fields: [],
		},
		{
			table: "mod_payroll_runs",
			key: "payslips",
			label: "Tambah slip",
			statusAction: true,
			from: ["DRAFT"],
			tone: "neutral",
			statusColumn: "status",
			request: { method: "post", path: "/api/v1/payroll/runs/{id}/payslips" },
			fields: [
				{
					name: "employee_id",
					label: "Pegawai",
					kind: "person",
					ref: "mod_employees",
					required: true,
				},
				...payslipFields(),
			],
		},
		{
			table: "mod_payroll_runs",
			key: "post",
			label: "Posting gaji",
			statusAction: true,
			from: ["DRAFT"],
			tone: "danger",
			statusColumn: "status",
			confirm:
				"Slip terkunci dan jurnal gaji dibuat. Periksa semua slip dulu, karena langkah ini tidak bisa dibatalkan.",
			request: { method: "post", path: "/api/v1/payroll/runs/{id}/post" },
			fields: [],
		},
	],
	mod_payslips: [
		{
			table: "mod_payslips",
			key: "edit",
			label: "Ubah slip",
			statusAction: false,
			tone: "neutral",
			statusColumn: "status",
			request: { method: "patch", path: "/api/v1/payroll/payslips/{id}" },
			// Posting locks every payslip of the run.
			hideWhen: (_, run) => run?.status === "POSTED",
			fields: payslipFields(true),
		},
	],
	mod_pos_sales: [
		{
			table: "mod_pos_sales",
			key: "receipt",
			label: "Cetak struk",
			statusAction: false,
			tone: "neutral",
			statusColumn: "status",
			permission: ["STORE_SELL", "STORE_MANAGE", "FINANCE_READ"],
			request: { method: "get", path: "/api/v1/pos/{id}" },
			dialog: () => import("./screens/shop/Receipt.svelte"),
			fields: [],
		},
		{
			table: "mod_pos_sales",
			key: "void",
			label: "Batalkan penjualan",
			statusAction: true,
			from: ["COMPLETED"],
			tone: "danger",
			statusColumn: "status",
			permission: ["STORE_SELL", "STORE_MANAGE", "FINANCE_WRITE"],
			confirm:
				"Permintaan ini dikirim ke admin. Stok, saldo, dan jurnal kembali setelah disetujui.",
			successMessage:
				"Permintaan pembatalan dikirim. Stok dan saldo kembali setelah disetujui.",
			request: { method: "post", path: "/api/v1/pos/{id}/void" },
			fields: [reason()],
		},
	],
	mod_asset_loans: [
		{
			table: "mod_asset_loans",
			key: "return",
			label: "Sudah kembali",
			statusAction: false,
			tone: "primary",
			statusColumn: "status",
			hideWhen: (row) => Boolean(row.returned_at),
			request: { method: "post", path: "/api/v1/assets/loans/{id}/return" },
			fields: [],
		},
	],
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
					required: true,
					hint: "Pindai atau ketik nomor yang tertempel di buku. Satu nomor untuk satu buku fisik.",
				},
			],
		},
	],
	ind_pkl_placements: [
		{
			table: "ind_pkl_placements",
			key: "journals",
			label: "Catat jurnal",
			statusAction: false,
			tone: "neutral",
			statusColumn: "status",
			request: {
				method: "post",
				path: "/api/v1/industry/placements/{id}/journals",
			},
			fields: [
				{
					name: "journal_date",
					label: "Tanggal",
					kind: "date",
					required: true,
					initial: today,
				},
				{
					name: "activity",
					label: "Kegiatan",
					kind: "textarea",
					required: true,
				},
				{
					name: "photo_key",
					label: "Foto kegiatan",
					kind: "file",
					accept: "image/*",
					required: false,
				},
			],
		},
	],
	rpt_cards: [
		{
			table: "rpt_cards",
			key: "publish",
			label: "Terbitkan",
			statusAction: true,
			tone: "primary",
			confirm: "Siswa dan walinya bisa melihat dan mencetak rapor ini dari portal.",
			successMessage: "Rapor terbit.",
			statusColumn: "status",
			from: ["DRAFT"],
			fields: [],
			toBody: () => ({ body: { status: "PUBLISHED" } }),
			request: {
				method: "post",
				path: "/api/v1/academic/report-cards/{id}/status",
			},
		},
		{
			table: "rpt_cards",
			key: "withdraw",
			label: "Tarik kembali",
			statusAction: true,
			tone: "danger",
			confirm:
				"Rapor kembali menjadi draf dan hilang dari portal sampai diterbitkan lagi.",
			successMessage: "Rapor ditarik kembali.",
			statusColumn: "status",
			from: ["PUBLISHED"],
			fields: [],
			toBody: () => ({ body: { status: "DRAFT" } }),
			request: {
				method: "post",
				path: "/api/v1/academic/report-cards/{id}/status",
			},
		},
		{
			table: "rpt_cards",
			key: "dispensations",
			label: "Beri dispensasi",
			statusAction: false,
			tone: "neutral",
			statusColumn: "status",
			request: {
				method: "post",
				path: "/api/v1/academic/report-cards/{id}/dispensations",
			},
			fields: [
				reason("Alasan rapor boleh dibuka"),
				{
					name: "valid_until",
					label: "Berlaku sampai",
					kind: "date",
					required: false,
				},
			],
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
	jrn_peer_reviews: [
		{
			table: "jrn_peer_reviews",
			key: "complete",
			label: "Isi hasil tinjauan",
			statusAction: false,
			tone: "primary",
			statusColumn: "status",
			hideWhen: (row) => Boolean(row.completed_at),
			request: {
				method: "post",
				path: "/api/v1/journal/submissions/{id}/reviews/{review_id}/complete",
				params: (row) => ({ id: row.submission_id, review_id: row.id }),
			},
			fields: [
				statusFieldOf("recommendation", "Rekomendasi", [
					"ACCEPT",
					"MINOR_REVISION",
					"MAJOR_REVISION",
					"REJECT",
				]),
				{
					name: "comments",
					label: "Catatan reviewer",
					kind: "textarea",
					required: false,
				},
			],
		},
	],
	qa_ptk_actions: [
		{
			table: "qa_ptk_actions",
			key: "verify",
			label: "Verifikasi",
			statusAction: false,
			tone: "primary",
			statusColumn: "status",
			hideWhen: (row) => Boolean(row.verified_at),
			request: { method: "post", path: "/api/v1/qa/ptk/{id}/verify" },
			fields: [
				{
					name: "verified_by",
					label: "Nama auditor",
					kind: "text",
					required: true,
				},
			],
		},
	],
	mod_wallet_mandates: [
		{
			table: "mod_wallet_mandates",
			key: "revoke",
			label: "Cabut mandat",
			statusAction: false,
			tone: "danger",
			statusColumn: "status",
			hideWhen: (row) => row.active === false,
			request: {
				method: "post",
				path: "/api/v1/wallet/{id}/mandates/{mandate_id}/revoke",
				params: (row) => ({ id: row.wallet_id, mandate_id: row.id }),
			},
			fields: [],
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
		{
			table: "mod_inventory_items",
			key: "price",
			label: "Ubah harga",
			statusAction: false,
			tone: "neutral",
			statusColumn: "status",
			request: {
				method: "patch",
				path: "/api/v1/inventory/items/{id}/price",
			},
			fields: [
				{
					...money("price_minor", "Harga jual"),
					initial: (row) => row.price_minor,
				},
			],
		},
	],
	// --- simple status flows (request statuses validated by the handler)
	edu_leave_permits: [
		{
			table: "edu_leave_permits",
			key: "status",
			label: "Putuskan izin",
			statusAction: true,
			tone: "primary",
			from: ["REQUESTED"],
			statusColumn: "status",
			fields: [statusFieldOf("status", "Keputusan", ["APPROVED", "REJECTED"])],
		},
		{
			table: "edu_leave_permits",
			key: "return",
			label: "Sudah kembali",
			statusAction: true,
			tone: "primary",
			from: ["APPROVED"],
			confirm: "Santri sudah berada di asrama lagi.",
			statusColumn: "status",
			fields: [],
			request: { method: "post", path: "/api/v1/boarding/leave-permits/{id}/status" },
			toBody: () => ({ body: { status: "RETURNED" } }),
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
	bk_referrals: [
		{
			table: "bk_referrals",
			key: "status",
			label: "Ubah status",
			statusAction: true,
			tone: "primary",
			statusColumn: "status",
			permission: "COUNSELING_WRITE",
			successMessage: "Status rujukan diperbarui.",
			fields: [
				{
					...statusFieldOf(
						"status",
						"Status",
						["OPEN", "IN_PROGRESS", "CLOSED"],
						(row) => row.status,
					),
					options: [
						{ value: "OPEN", label: "Baru dirujuk" },
						{ value: "IN_PROGRESS", label: "Sedang ditangani" },
						{ value: "CLOSED", label: "Selesai" },
					],
				},
				{
					name: "outcome",
					label: "Hasil rujukan",
					kind: "textarea",
					required: false,
					hint: "Wajib diisi bila rujukan selesai.",
					initial: (row) => row.outcome ?? "",
				},
			],
			toBody: (values) =>
				values.status === "CLOSED" && isBlank(values.outcome)
					? { errors: { outcome: "Tulis hasil rujukan sebelum menutupnya." } }
					: { body: values },
		},
	],
	bk_behavior_contracts: [
		{
			table: "bk_behavior_contracts",
			key: "status",
			label: "Nilai kontrak",
			statusAction: true,
			tone: "primary",
			from: ["ACTIVE"],
			statusColumn: "status",
			permission: "COUNSELING_WRITE",
			successMessage: "Kontrak sudah dinilai.",
			fields: [
				statusFieldOf("status", "Hasil kontrak", ["FULFILLED", "BROKEN"]),
			],
		},
		{
			table: "bk_behavior_contracts",
			key: "reopen",
			label: "Aktifkan lagi",
			statusAction: true,
			tone: "neutral",
			from: ["FULFILLED", "BROKEN"],
			confirm: "Penilaian kontrak dibatalkan dan isinya bisa diubah lagi.",
			statusColumn: "status",
			permission: "COUNSELING_WRITE",
			successMessage: "Kontrak aktif lagi.",
			request: {
				method: "post",
				path: "/api/v1/counseling/behavior-contracts/{id}/status",
			},
			fields: [],
			toBody: () => ({ body: { status: "ACTIVE" } }),
		},
	],
	bk_classical_services: [
		{
			table: "bk_classical_services",
			key: "status",
			label: "Catat pelaksanaan",
			statusAction: true,
			tone: "primary",
			from: ["PLANNED"],
			statusColumn: "status",
			permission: "COUNSELING_WRITE",
			successMessage: "Layanan klasikal selesai dicatat.",
			fields: [
				{
					name: "evaluation_process",
					label: "Evaluasi proses",
					kind: "textarea",
					required: false,
					hint: "Bagaimana siswa mengikuti layanan.",
					initial: (row) => row.evaluation_process ?? "",
				},
				{
					name: "evaluation_result",
					label: "Evaluasi hasil",
					kind: "textarea",
					required: false,
					hint: "Apa yang berubah atau dipahami siswa.",
					initial: (row) => row.evaluation_result ?? "",
				},
			],
			toBody: (values) => ({ body: { ...values, status: "DONE" } }),
		},
		{
			table: "bk_classical_services",
			key: "reopen",
			label: "Batalkan pelaksanaan",
			statusAction: true,
			tone: "neutral",
			from: ["DONE"],
			confirm: "Layanan kembali berstatus direncanakan. Evaluasinya tetap ada.",
			statusColumn: "status",
			permission: "COUNSELING_WRITE",
			successMessage: "Layanan kembali direncanakan.",
			request: {
				method: "post",
				path: "/api/v1/counseling/classical-services/{id}/status",
			},
			fields: [],
			toBody: () => ({ body: { status: "PLANNED" } }),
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
					kind: "entity",
					ref: "core_users",
					required: true,
					hint: "Orang ini dapat membaca berkas kasus sampai tanggal di bawah.",
				},
				{
					name: "expires_at",
					label: "Berlaku sampai",
					kind: "date",
					required: false,
				},
			],
			// The last day still counts, so access ends when that day does.
			toBody: ({ expires_at, ...body }) => ({
				body: {
					...body,
					expires_at: expires_at ? `${expires_at}T23:59:59+07:00` : null,
				},
			}),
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
	edu_study_groups: [
		{
			table: "edu_study_groups",
			key: "members",
			label: "Atur anggota",
			statusAction: false,
			tone: "neutral",
			statusColumn: "status",
			request: {
				method: "patch",
				path: "/api/v1/academic/study-groups/{id}/members",
			},
			dialog: () => import("./screens/academic/ClassMembers.svelte"),
			fields: [],
		},
	],
	edu_teaching_assignments: [
		{
			table: "edu_teaching_assignments",
			key: "roster",
			label: "Bagi siswa",
			statusAction: true,
			tone: "neutral",
			from: ["ACTIVE"],
			statusColumn: "status",
			schedulerOnly: true,
			request: {
				method: "put",
				path: "/api/v1/academic/teaching-assignments/{id}/roster",
			},
			dialog: () => import("./screens/timetable/GroupRoster.svelte"),
			fields: [],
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
			key: "revise",
			label: "Kembalikan ke draf",
			statusAction: true,
			tone: "neutral",
			from: ["SUBMITTED", "APPROVED"],
			confirm:
				"Modul bisa diubah lagi. Setelah itu perlu diajukan dan disetujui ulang.",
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
		{
			table: "jrn_submissions",
			key: "reviews",
			label: "Tugaskan reviewer",
			statusAction: true,
			from: ["SUBMITTED", "UNDER_REVIEW"],
			tone: "neutral",
			statusColumn: "status",
			request: {
				method: "post",
				path: "/api/v1/journal/submissions/{id}/reviews",
			},
			fields: [
				{
					name: "reviewer_ref",
					label: "Nama reviewer",
					kind: "text",
					required: true,
				},
				{
					name: "due_on",
					label: "Batas waktu",
					kind: "date",
					required: false,
				},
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
				{ ...note("Catatan peninjau"), name: "review_note" },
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
	ppdb_waves: [
		{
			table: "ppdb_waves",
			key: "status",
			label: "Buka atau tutup pendaftaran",
			statusAction: true,
			tone: "primary",
			statusColumn: "status",
			successMessage: "Status gelombang diubah.",
			fields: [
				statusFieldOf("status", "Status", ["OPEN", "CLOSED"], (row) =>
					row.status === "OPEN" ? "CLOSED" : "OPEN",
				),
			],
		},
	],
	ppdb_applications: [
		{
			table: "ppdb_applications",
			key: "enroll",
			label: "Jadikan peserta didik",
			statusAction: true,
			tone: "primary",
			from: ["ACCEPTED", "ENROLLED"],
			statusColumn: "status",
			hideWhen: (row) => Boolean(row.enrolled_student_id),
			confirm:
				"Pendaftar masuk ke data peserta didik. Bila ia mendaftar lewat web, akunnya menjadi akun peserta didik.",
			successMessage: "Pendaftar sudah tercatat sebagai peserta didik.",
			fields: [
				{
					name: "study_group_id",
					label: "Kelas (opsional)",
					kind: "entity",
					ref: "edu_study_groups",
					required: false,
					hint: "Bisa diisi nanti di data peserta didik.",
				},
				{ name: "nis", label: "NIS (opsional)", kind: "text", required: false },
				{ name: "nisn", label: "NISN (opsional)", kind: "text", required: false },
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
					placeholder:
						"Ringkas hasil tindak lanjut bila menyelesaikan disposisi",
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
	pddikti_sync_configs: [
		{
			table: "pddikti_sync_configs",
			key: "job",
			label: "Kirim data",
			statusAction: false,
			tone: "primary",
			statusColumn: "status",
			hideWhen: (row) => row.is_active === false,
			successMessage:
				"Data diperiksa. Buka Job sinkron untuk melihat hasilnya dan mengirimkannya.",
			request: { method: "post", path: "/api/v1/pddikti/jobs" },
			fields: [
				{
					name: "sheet",
					label: "Data",
					kind: "textarea",
					required: true,
					placeholder: "Salin dari Excel, lalu tempel di sini.",
					hint: "Baris pertama berisi nama kolom, baris berikutnya berisi data.",
				},
			],
			toBody: syncJobBody,
		},
	],
	pddikti_sync_jobs: [
		{
			table: "pddikti_sync_jobs",
			key: "dispatch",
			label: "Kirim ke Neo Feeder",
			statusAction: true,
			tone: "primary",
			// `status` is the check of the rows; the delivery itself is `transport_status`.
			from: ["PENDING", "FAILED"],
			statusColumn: "transport_status",
			hideWhen: (row) =>
				row.direction !== "PUSH" || row.preflight_passed === false,
			fields: [],
		},
	],
	pt_academic_leaves: [
		{
			table: "pt_academic_leaves",
			key: "decide",
			label: "Putuskan",
			statusAction: true,
			tone: "primary",
			from: ["PENDING"],
			statusColumn: "status",
			permission: "APPROVE",
			successMessage: "Keputusan cuti disimpan.",
			fields: [decision()],
		},
		{
			table: "pt_academic_leaves",
			key: "reopen",
			label: "Batalkan keputusan",
			statusAction: true,
			tone: "neutral",
			from: ["APPROVED", "REJECTED"],
			confirm:
				"Pengajuan kembali menunggu keputusan. Bila tadinya disetujui, status semester mahasiswa kembali aktif.",
			statusColumn: "status",
			permission: "APPROVE",
			successMessage: "Pengajuan cuti kembali menunggu keputusan.",
			request: {
				method: "post",
				path: "/api/v1/higher_ed/academic-leaves/{id}/decide",
			},
			fields: [],
			toBody: () => ({ body: { decision: "PENDING" } }),
		},
	],
	pst_halaqahs: [
		{
			table: "pst_halaqahs",
			key: "members",
			label: "Atur anggota",
			statusAction: false,
			tone: "neutral",
			statusColumn: "status",
			permission: "ACADEMIC_WRITE",
			request: {
				method: "patch",
				path: "/api/v1/boarding/halaqahs/{id}/members",
			},
			dialog: () => import("./screens/boarding/HalaqahMembers.svelte"),
			fields: [],
		},
	],
	crs_sessions: [
		{
			table: "crs_sessions",
			key: "attendance",
			label: "Isi presensi",
			statusAction: false,
			tone: "neutral",
			statusColumn: "status",
			permission: "ACADEMIC_WRITE",
			dialog: () => import("./screens/marks/SessionAttendance.svelte"),
			fields: [],
		},
	],
	saf_extracurriculars: [
		{
			table: "saf_extracurriculars",
			key: "grades",
			label: "Isi nilai",
			statusAction: false,
			tone: "neutral",
			statusColumn: "status",
			permission: "TEACHING_WRITE",
			request: {
				method: "post",
				path: "/api/v1/academic/extracurricular-grades/sheet",
			},
			writes: "rpt_extracurricular_grades",
			dialog: () => import("./screens/marks/ExtracurricularSheet.svelte"),
			fields: [],
		},
	],
	ltr_requests: [
		{
			table: "ltr_requests",
			key: "status",
			label: "Jawab ajuan",
			statusAction: true,
			tone: "primary",
			from: ["SUBMITTED", "PROCESSING", "APPROVED", "SIGNED"],
			statusColumn: "status",
			permission: "LETTER_PROCESS",
			successMessage: "Ajuan dijawab dan pemohon diberi tahu.",
			fields: [
				{
					...statusFieldOf("status", "Jawaban", [
						"PROCESSING",
						"DONE",
						"REJECTED",
					]),
					options: [
						{ value: "PROCESSING", label: "Sedang diproses" },
						{ value: "DONE", label: "Surat selesai" },
						{ value: "REJECTED", label: "Ditolak" },
					],
				},
				{
					name: "reply",
					label: "Pesan untuk pemohon",
					kind: "textarea",
					required: false,
					hint: "Tulis tempat mengambil surat, atau alasan bila ditolak.",
					initial: (row) => row.reply ?? "",
				},
			],
			toBody: (values) =>
				values.status === "REJECTED" && isBlank(values.reply)
					? { errors: { reply: "Tulis alasan penolakan agar pemohon tahu." } }
					: { body: values },
		},
	],
	pos_products: [
		{
			table: "pos_products",
			key: "stock",
			label: "Koreksi stok",
			statusAction: false,
			tone: "neutral",
			statusColumn: "status",
			permission: "STORE_MANAGE",
			successMessage: "Stok diperbarui dan tercatat di mutasi stok.",
			fields: [
				{
					name: "kind",
					label: "Yang dicatat",
					kind: "radio",
					required: true,
					options: [
						{ value: "OPNAME", label: "Hasil hitung ulang di rak" },
						{ value: "RUSAK", label: "Barang rusak atau hilang" },
					],
					initial: () => "OPNAME",
				},
				{
					name: "quantity",
					label: "Jumlah",
					kind: "number",
					required: true,
					hint: "Untuk hitung ulang, isi jumlah yang ada di rak sekarang. Untuk barang rusak atau hilang, isi berapa yang berkurang.",
				},
				note(),
			],
		},
	],
	pos_shifts: [
		{
			table: "pos_shifts",
			key: "close",
			label: "Tutup shift",
			statusAction: true,
			tone: "primary",
			from: ["OPEN"],
			statusColumn: "status",
			permission: "STORE_SELL",
			allowed: ownDrawer,
			dialog: () => import("./screens/shop/CloseShift.svelte"),
			fields: [],
		},
		{
			table: "pos_shifts",
			key: "deposit",
			label: "Catat setoran",
			statusAction: true,
			tone: "primary",
			from: ["CLOSED"],
			// Closed by the system without a count, or everything went back to buyers.
			hideWhen: (row) => leftToDeposit(row) <= 0,
			allowed: ownDrawer,
			statusColumn: "status",
			permission: "STORE_SELL",
			successMessage: "Setoran tercatat. Pengelola toko atau bendahara memeriksanya.",
			fields: [
				{
					...money("deposited_minor", "Uang yang disetor"),
					initial: leftToDeposit,
					hint: "Kurangi bila sebagian ditinggal di laci untuk kembalian. Uang yang dikembalikan ke pembeli setelah shift ditutup sudah dipotong.",
				},
			],
		},
		{
			table: "pos_shifts",
			key: "verify",
			label: "Verifikasi",
			statusAction: true,
			tone: "primary",
			from: ["CLOSED", "DEPOSITED"],
			confirm:
				"Pastikan uang yang diterima sesuai catatan. Selisih kas, bila ada, masuk jurnal setelah ini.",
			statusColumn: "status",
			permission: ["STORE_MANAGE", "FINANCE_WRITE"],
			// Someone else counts along: never the cashier of the shift.
			allowed: (row, rights) => row.cashier_user_id !== rights.userId,
			successMessage: "Shift sudah diverifikasi.",
			fields: [],
		},
	],
	pos_consignment_payouts: [
		{
			table: "pos_consignment_payouts",
			key: "cancel",
			label: "Batalkan pembayaran",
			statusAction: true,
			tone: "danger",
			from: ["PAID"],
			confirm:
				"Pakai ini bila uangnya ternyata belum diserahkan. Barangnya kembali menjadi utang, dan jurnalnya dibalik.",
			statusColumn: "status",
			permission: "STORE_MANAGE",
			successMessage:
				"Pembayaran dibatalkan. Barangnya kembali ke menu Utang titipan.",
			fields: [],
		},
	],
	pos_purchases: [
		{
			table: "pos_purchases",
			key: "order",
			label: "Tandai dipesan",
			statusAction: true,
			tone: "primary",
			from: ["DRAFT"],
			confirm:
				"Tandai setelah pesanan disampaikan ke pemasok. Daftar barang terkunci, kecuali dikembalikan ke draf.",
			statusColumn: "status",
			permission: "STORE_MANAGE",
			successMessage: "Pembelian ditandai sudah dipesan.",
			request: PURCHASE_STATUS,
			fields: [],
			toBody: () => ({ body: { status: "ORDERED" } }),
		},
		{
			table: "pos_purchases",
			key: "receive",
			label: "Terima barang",
			statusAction: true,
			tone: "primary",
			from: ["DRAFT", "ORDERED"],
			statusColumn: "status",
			permission: "STORE_MANAGE",
			successMessage: "Barang diterima, stok bertambah, dan utang ke pemasok tercatat.",
			request: PURCHASE_STATUS,
			fields: [
				{
					name: "received_on",
					label: "Tanggal terima",
					kind: "date",
					required: true,
					initial: today,
					hint: "Stok bertambah dan harga modal ikut harga beli ini. Tidak bisa dibatalkan.",
				},
			],
			toBody: (values) => ({ body: { ...values, status: "RECEIVED" } }),
		},
		{
			table: "pos_purchases",
			key: "pay",
			label: "Catat lunas",
			statusAction: false,
			tone: "neutral",
			from: ["ORDERED", "RECEIVED"],
			hideWhen: (row) => row.payment_status === "PAID",
			confirm: "Pembelian ini ditandai lunas dan kas berkurang di jurnal. Barang titipan tidak ikut dihitung: bayar yang sudah terjual lewat menu Utang titipan.",
			statusColumn: "status",
			permission: "STORE_MANAGE",
			successMessage: "Pembelian ditandai lunas.",
			request: PURCHASE_PAYMENT,
			fields: [],
			toBody: () => ({ body: { payment_status: "PAID" } }),
		},
		{
			table: "pos_purchases",
			key: "unpay",
			label: "Batalkan lunas",
			statusAction: false,
			tone: "neutral",
			from: ["ORDERED", "RECEIVED"],
			hideWhen: (row) => row.payment_status !== "PAID",
			confirm: "Pembelian ini kembali berstatus belum bayar.",
			statusColumn: "status",
			permission: "STORE_MANAGE",
			successMessage: "Pembelian kembali belum bayar.",
			request: PURCHASE_PAYMENT,
			fields: [],
			toBody: () => ({ body: { payment_status: "UNPAID" } }),
		},
		{
			table: "pos_purchases",
			key: "revise",
			label: "Ubah atau batalkan",
			statusAction: true,
			tone: "neutral",
			from: ["ORDERED"],
			hideWhen: (row) => row.payment_status === "PAID",
			statusColumn: "status",
			permission: "STORE_MANAGE",
			successMessage: "Status pembelian diperbarui.",
			request: PURCHASE_STATUS,
			fields: [
				{
					name: "status",
					label: "Pesanan ini",
					kind: "radio",
					required: true,
					options: [
						{ value: "DRAFT", label: "Kembalikan ke draf untuk diubah" },
						{ value: "CANCELLED", label: "Batalkan" },
					],
				},
			],
		},
		{
			table: "pos_purchases",
			key: "reopen",
			label: "Buka lagi",
			statusAction: true,
			tone: "neutral",
			from: ["CANCELLED"],
			confirm: "Pembelian kembali menjadi draf dan bisa diubah lagi.",
			statusColumn: "status",
			permission: "STORE_MANAGE",
			successMessage: "Pembelian kembali menjadi draf.",
			request: PURCHASE_STATUS,
			fields: [],
			toBody: () => ({ body: { status: "DRAFT" } }),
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
				statusFieldOf(
					"status",
					"Tahap",
					["PROPOSAL", "SEMINAR", "DEFENSE", "REVISION", "GRADUATED"],
					(row) => row.stage,
				),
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
		{
			table: "qa_ami_findings",
			key: "ptk",
			label: "Tambah tindakan koreksi",
			statusAction: false,
			tone: "neutral",
			statusColumn: "status",
			request: { method: "post", path: "/api/v1/qa/findings/{id}/ptk" },
			fields: [
				{
					name: "action",
					label: "Tindakan",
					kind: "textarea",
					required: true,
				},
				{
					name: "evidence_key",
					label: "Bukti",
					kind: "file",
					accept: ".pdf,image/*",
					required: false,
				},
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
		{
			table: "repo_items",
			key: "files",
			label: "Tambah berkas",
			statusAction: false,
			tone: "neutral",
			statusColumn: "status",
			request: { method: "post", path: "/api/v1/repository/items/{id}/files" },
			fields: [
				{
					name: "chapter",
					label: "Bagian",
					kind: "text",
					required: true,
					placeholder: "Mis. Bab 1 atau Lampiran",
				},
				{
					name: "file_key",
					label: "Berkas",
					kind: "file",
					accept: ".pdf",
					required: true,
				},
				statusFieldOf(
					"access_level",
					"Siapa yang boleh membuka",
					["PUBLIC", "CAMPUS", "EMBARGOED"],
					() => "CAMPUS",
				),
				{
					name: "embargo_until",
					label: "Ditutup sampai",
					kind: "date",
					required: false,
					hint: "Hanya untuk berkas yang diembargo.",
				},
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
			confirm:
				"Kiriman uji dikirim dalam beberapa detik. Hasilnya tampil di daftar Kiriman.",
			statusColumn: "status",
			fields: [],
		},
		{
			table: "oapi_webhooks",
			key: "secret",
			label: "Ganti kunci tanda tangan",
			statusAction: false,
			tone: "neutral",
			confirm:
				"Kunci lama langsung tidak berlaku. Pasang kunci baru di aplikasi penerima, kalau tidak kirimannya akan ditolak.",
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
		{
			table: "saf_evote_elections",
			key: "voters",
			label: "Tambah pemilih",
			statusAction: true,
			from: ["DRAFT", "OPEN"],
			tone: "neutral",
			statusColumn: "status",
			request: { method: "post", path: "/api/v1/evote/elections/{id}/voters" },
			fields: [
				{
					name: "student_id",
					label: "Peserta didik",
					kind: "person",
					ref: "mod_students",
					required: true,
				},
			],
		},
	],
};

/** Pasted spreadsheet rows as the rows of a sync job; the first line names the columns. */
export function syncJobBody(
	values: Record<string, unknown>,
	row: Row,
): { body: Record<string, unknown> } | { errors: Record<string, string> } {
	const [header = [], ...lines] = readCsv(String(values.sheet ?? "").trim())
		.sheets[0].rows;
	const names = header.map((cell) => cellText(cell).trim());
	if (!names.length || names.some((name) => !name))
		return {
			errors: { sheet: "Baris pertama harus berisi nama semua kolom." },
		};
	const rows = lines
		.map((line) => names.map((_, index) => cellText(line[index]).trim()))
		.filter((line) => line.some(Boolean))
		.map((line) =>
			Object.fromEntries(names.map((name, index) => [name, line[index]])),
		);
	if (!rows.length)
		return { errors: { sheet: "Belum ada baris data di bawah nama kolom." } };
	return { body: { config_id: row.id, direction: "PUSH", rows } };
}

/** Actions for a table, filtered to endpoints that really exist. */
export function actionsFor(
	table: string,
	moduleCode?: string,
	role?: ActiveRole | null,
	rights?: Rights,
): RowAction[] {
	// Actions always attach to the module's direct route; the generic `/rows` path only
	// provides GET/PATCH/DELETE, so it never has workflow actions.
	const base = readEndpointForTable(table, moduleCode);
	const offered = (ACTIONS[table] ?? []).filter((action) => {
		if (!base && !action.request) return false;
		if (action.schedulerOnly && NOT_SCHEDULERS.has(role?.role_code ?? ""))
			return false;
		const { method, path } = action.request ?? {
			method: "post",
			path: `${base}/{id}/${action.key}`,
		};
		if (
			rights &&
			!(
				holds(rights, action.permission) &&
				holds(rights, routePermissions(path, method)) &&
				installed(rights, action.writes ?? table)
			)
		)
			return false;
		return (
			routeAllows(path, method) && mayWrite(role, moduleCode, method, path)
		);
	});
	if (!rights) return offered;
	return offered.map((action) => {
		const { allowed, hideWhen } = action;
		return allowed
			? {
					...action,
					hideWhen: (row, parent) =>
						!allowed(row, rights) || Boolean(hideWhen?.(row, parent)),
				}
			: action;
	});
}

/**
 * The status column & actions that apply to a row. Actions whose source status does not match are not
 * shown, so buttons the handler would certainly reject are never visible.
 */
export function actionsForRow(
	actions: RowAction[],
	row: Row,
	parent?: Row,
): RowAction[] {
	return actions.filter((action) => {
		if (action.hideWhen?.(row, parent)) return false;
		if (!action.from?.length) return true;
		const current = row[action.statusColumn];
		return current == null || action.from.includes(String(current));
	});
}

/** The name of the status column that is meaningful for this view. */
export function statusColumnOf(table: string): string {
	return statusField(table);
}

export type { ViewConfig };
