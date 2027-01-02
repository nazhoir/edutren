// What each `/api/v1/portal/*` list shows, and what its owner can request from that page.
import type { Component } from "svelte";
import type { ColumnDef, Row } from "../../shared/core/index";
import { MODULES, type ViewConfig } from "../../modules/index";
import { SCHEMA } from "../../shared/schema/schema";
import type { AddForm } from "../data/childForm";
import { formSections, liveColumns, type TypedField, typedField } from "../data/form";

/** A column of the table, or a name the server sends along (`student_name`) with its label. */
type PortalColumn = string | { name: string; label: string };

interface PortalTable {
	table: string;
	columns: PortalColumn[];
	/** What may be sent from the page; the first entry for the portal area is used. */
	add?: PortalAdd | PortalAdd[];
	open?: PortalOpen | PortalOpen[];
}

/** What one row of a portal list opens. */
export interface PortalOpen {
	label: string;
	icon: string;
	shown: (row: Row) => boolean;
	/** The main thing to do with the row. */
	primary?: boolean;
	/** Portal areas that have it; everyone when left out. */
	homes?: string[];
	/** Module it needs next to the one of the list. */
	needs?: string;
	/** The page it opens; without it the dialog. */
	href?: (row: Row, home: string) => string;
	dialog?: () => Promise<{
		default: Component<{
			row: Row;
			onClose: () => void;
			/** Something changed: close, tell it, and read the list again. */
			onDone: (message: string) => void;
			base?: string;
		}>;
	}>;
}

interface PortalAdd {
	/** Module and view whose form is reused. */
	module: string;
	view: string;
	fields: string[];
	button: string;
	title: string;
	saved: string;
	/** Endpoint for portal accounts, which may not use the staff route. */
	endpoint?: string;
	/** What portal accounts are shown differently from staff. */
	overrides?: ViewConfig["fields"];
	/** Lists to pick from, per field; portal accounts may not read the staff ones. */
	lists?: Record<string, string>;
	/** What to say instead of opening the form when a list turns out to be empty, per field. */
	missing?: Record<string, string>;
	/** Field that needs no asking when its list holds a single row, e.g. the only child. */
	single?: string;
	/** Values the portal already knows. */
	fixed?: Record<string, unknown>;
	/** Portal areas that may send this request. */
	homes: string[];
}

const P = "/api/v1/portal";
const name = (column: string, label: string): PortalColumn => ({
	name: column,
	label,
});

/** A bill with something left to pay. */
const owes = (row: Row) =>
	(row.status === "UNPAID" || row.status === "PARTIAL") &&
	Number(row.total_minor) > Number(row.paid_minor);

const LETTER_KIND = { template_id: { label: "Jenis surat" } };
const NO_LETTERS =
	"Sekolah belum menyiapkan jenis surat yang bisa diajukan dari sini. Hubungi tata usaha sekolah.";

/** Employees ask through the staff route, which reads the workspace's own letter types. */
const STAFF_LETTERS = {
	overrides: LETTER_KIND,
	lists: { template_id: "/api/v1/letters/templates" },
	missing: { template_id: NO_LETTERS },
};

const LETTER_REQUEST = {
	module: "letters",
	view: "ajuan",
	button: "Ajukan surat",
	title: "Ajukan surat",
	saved: "Ajuan surat terkirim. Jawaban tata usaha tampil di daftar ini.",
};

export const PORTAL_TABLES: Record<string, PortalTable> = {
	[`${P}/attendance`]: {
		table: "mod_attendance",
		columns: ["attendance_date", "status", "check_in", "check_out", "note"],
	},
	[`${P}/time_off/requests`]: {
		table: "mod_leave_requests",
		columns: ["leave_type", "start_date", "end_date", "reason", "status"],
		add: {
			module: "time_off",
			view: "permohonan",
			fields: ["leave_type", "start_date", "end_date", "reason"],
			button: "Ajukan cuti",
			title: "Ajukan cuti atau izin",
			saved: "Permohonan cuti terkirim dan menunggu keputusan.",
			homes: ["/teacher", "/staff"],
		},
	},
	[`${P}/expenses`]: {
		table: "mod_expense_claims",
		columns: ["created_at", "note", "receipt_number", "amount_minor", "status"],
		add: {
			module: "expenses",
			view: "klaim",
			fields: ["amount_minor", "receipt_number", "receipt_key", "note"],
			button: "Ajukan klaim",
			title: "Ajukan klaim biaya",
			saved: "Klaim terkirim dan menunggu keputusan.",
			homes: ["/teacher", "/staff"],
		},
	},
	[`${P}/appraisals/records`]: {
		table: "mod_appraisals",
		columns: [
			name("cycle_name", "Siklus penilaian"),
			"kpi_score",
			"supervision_note",
			"status",
		],
	},
	[`${P}/letters/requests`]: {
		table: "ltr_requests",
		columns: [
			"created_at",
			name("template_name", "Jenis surat"),
			"purpose",
			"needed_by",
			"status",
			"reply",
		],
		add: [
			{
				...LETTER_REQUEST,
				fields: ["template_id", "purpose", "needed_by", "note"],
				fixed: { requester_kind: "GURU" },
				...STAFF_LETTERS,
				homes: ["/teacher"],
			},
			{
				...LETTER_REQUEST,
				fields: ["template_id", "purpose", "needed_by", "note"],
				fixed: { requester_kind: "PEGAWAI" },
				...STAFF_LETTERS,
				homes: ["/staff"],
			},
			{
				...LETTER_REQUEST,
				fields: ["template_id", "purpose", "needed_by", "note"],
				endpoint: `${P}/letters/requests`,
				overrides: LETTER_KIND,
				lists: { template_id: `${P}/letters/templates` },
				missing: { template_id: NO_LETTERS },
				homes: ["/student"],
			},
			{
				...LETTER_REQUEST,
				fields: ["student_id", "template_id", "purpose", "needed_by", "note"],
				endpoint: `${P}/letters/requests`,
				overrides: {
					...LETTER_KIND,
					student_id: { label: "Untuk anak", required: true },
				},
				lists: {
					student_id: `${P}/letters/students`,
					template_id: `${P}/letters/templates`,
				},
				missing: {
					student_id:
						"Akun Anda belum terhubung dengan data siswa. Hubungi tata usaha sekolah.",
					template_id: NO_LETTERS,
				},
				single: "student_id",
				homes: ["/guardian"],
			},
		],
	},
	[`${P}/id_cards`]: {
		table: "mod_id_cards",
		columns: ["holder_name", "issued_at", "valid_until", "status"],
	},
	[`${P}/payroll/payslips`]: {
		table: "mod_payslips",
		columns: [
			name("period", "Periode"),
			"base_minor",
			"expenses_minor",
			"gross_minor",
			"employee_bpjs_minor",
			"pph21_minor",
			"net_minor",
		],
		open: {
			label: "Cetak slip",
			icon: "printer",
			shown: () => true,
			dialog: () => import("../../modules/hr/screens/PayslipDialog.svelte"),
		},
	},
	[`${P}/academic/grades`]: {
		table: "grd_scores",
		columns: [
			name("subject", "Mata pelajaran"),
			name("component_name", "Penilaian"),
			"score",
			"letter",
			"narrative",
		],
	},
	[`${P}/academic/semesters`]: {
		table: "pt_student_semesters",
		columns: [
			"semester_no",
			name("period_name", "Periode"),
			"credits_taken",
			"credits_total",
			"ips",
			"ipk",
			"status",
		],
	},
	[`${P}/academic/schedules`]: {
		table: "edu_schedules",
		columns: [
			"day_of_week",
			"starts_minute",
			"ends_minute",
			"subject",
			name("employee_name", "Pengajar"),
			"room",
		],
	},
	[`${P}/higher_ed/schedule`]: {
		table: "pt_class_offerings",
		columns: [
			"day_of_week",
			"starts_minute",
			"ends_minute",
			name("course_name", "Mata kuliah"),
			"class_code",
			name("lecturer_name", "Dosen"),
			"room",
			"schedule_label",
			name("period_name", "Semester"),
		],
	},
	[`${P}/higher_ed/teaching-schedule`]: {
		table: "pt_class_offerings",
		columns: [
			"day_of_week",
			"starts_minute",
			"ends_minute",
			name("course_name", "Mata kuliah"),
			"class_code",
			"room",
			"schedule_label",
			name("period_name", "Semester"),
		],
	},
	[`${P}/academic/report-cards`]: {
		table: "rpt_cards",
		columns: [name("period_name", "Semester"), "published_at", "status"],
		open: {
			label: "Cetak rapor",
			icon: "printer",
			shown: () => true,
			dialog: () => import("../../modules/education/report-cards/ReportCardDialog.svelte"),
		},
	},
	[`${P}/boarding/tahfidz`]: {
		table: "edu_tahfidz_logs",
		columns: [
			"recorded_on",
			"kind",
			"surah",
			"ayah_from",
			"ayah_to",
			"grade",
			"note",
		],
	},
	[`${P}/boarding/prayer`]: {
		table: "pst_prayer_attendance",
		columns: ["prayer_date", "prayer", "status", "note"],
	},
	[`${P}/boarding/placements`]: {
		table: "edu_dorm_placements",
		columns: [
			name("dormitory_name", "Asrama"),
			"room",
			"starts_on",
			"ends_on",
			"status",
		],
	},
	[`${P}/boarding/leave-permits`]: {
		table: "edu_leave_permits",
		columns: ["kind", "purpose", "starts_at", "ends_at", "status"],
	},
	[`${P}/boarding/visits`]: {
		table: "pst_visits",
		columns: ["visit_date", "slot_label", "visitor_name", "status"],
	},

	[`${P}/courses/assessments`]: {
		table: "crs_assessments",
		columns: [
			name("unit_name", "Unit kompetensi"),
			"score",
			"result",
			"assessed_on",
		],
	},
	[`${P}/wallet`]: {
		table: "mod_wallets",
		columns: [
			"balance_minor",
			"daily_limit_minor",
			"spent_today_minor",
			"status",
		],
	},
	[`${P}/discipline/points`]: {
		table: "saf_discipline_points",
		columns: ["recorded_on", "category", "points", "note", "sanction"],
	},
	[`${P}/invoicing`]: {
		table: "mod_invoices",
		columns: [
			"title",
			"invoice_number",
			"due_on",
			"total_minor",
			"paid_minor",
			"status",
			name("transfer_status", "Bukti transfer"),
		],
		open: [
			{
				label: "Bayar online",
				icon: "credit-card",
				primary: true,
				homes: ["/guardian", "/student"],
				needs: "payments",
				shown: (row) =>
					owes(row) && row.online_ready === true && row.online_status !== "PENDING",
				dialog: () => import("../../modules/finance/screens/online/PayOnline.svelte"),
			},
			{
				label: "Lanjutkan bayar online",
				icon: "credit-card",
				primary: true,
				homes: ["/guardian", "/student"],
				needs: "payments",
				shown: (row) => owes(row) && row.online_status === "PENDING",
				dialog: () => import("../../modules/finance/screens/online/PayOnline.svelte"),
			},
			{
				label: "Bayar lewat transfer",
				icon: "banknote",
				primary: true,
				homes: ["/guardian", "/student"],
				needs: "payments",
				shown: (row) => owes(row) && row.transfer_status !== "PENDING",
				dialog: () => import("../../modules/finance/screens/transfers/PayByTransfer.svelte"),
			},
			{
				label: "Bayar dari dompet",
				icon: "wallet",
				primary: true,
				homes: ["/guardian"],
				needs: "wallet",
				shown: owes,
				dialog: () => import("../../modules/finance/screens/billing/PayFromWallet.svelte"),
			},
			{
				label: "Unduh kuitansi",
				icon: "download",
				shown: (row) => Number(row.paid_minor) > 0 || row.status === "CREDITED",
				dialog: () => import("../../modules/finance/screens/receipts/PaymentReceipt.svelte"),
			},
		],
	},
	[`${P}/elearning/courses`]: {
		table: "lms_courses",
		columns: ["title", "subject", name("study_group_name", "Kelas"), "status"],
		open: {
			label: "Buka kelas",
			icon: "monitor",
			primary: true,
			shown: () => true,
			href: (row, home) => `${home}/classes/${row.id}`,
		},
	},
	[`${P}/library/catalog`]: {
		table: "lib_catalog_books",
		columns: ["title", "author", "publisher", "published_year", "isbn"],
	},
	[`${P}/evote/elections`]: {
		table: "saf_evote_elections",
		columns: [
			"title",
			"starts_at",
			"ends_at",
			"status",
			name("has_voted", "Sudah memilih"),
		],
		open: [
			{
				label: "Pilih",
				icon: "vote",
				primary: true,
				shown: (row) => row.can_vote === true,
				dialog: () => import("../../modules/evote/VoteDialog.svelte"),
			},
			{
				label: "Lihat hasil",
				icon: "bar-chart",
				shown: (row) => Array.isArray(row.results),
				dialog: () => import("../../modules/evote/VoteDialog.svelte"),
			},
		],
	},
	[`${P}/counseling/requests`]: {
		table: "bk_requests",
		columns: ["topic", "description", "preferred_on", "status"],
		add: {
			module: "counseling",
			view: "permintaan",
			fields: ["topic", "description", "preferred_on"],
			button: "Minta sesi konseling",
			title: "Minta sesi konseling",
			saved: "Permintaan terkirim. Konselor akan menentukan jadwalnya.",
			endpoint: `${P}/counseling/requests`,
			homes: ["/student"],
		},
	},
	[`${P}/industry/placements`]: {
		table: "ind_pkl_placements",
		columns: [
			name("partner_name", "Tempat PKL"),
			"mentor_name",
			"starts_on",
			"ends_on",
			"status",
		],
	},
};

/** What the rows of this list open for this portal area. */
export const portalOpeners = (
	endpoint: string,
	home: string,
	enabledModules: readonly string[],
): PortalOpen[] =>
	[PORTAL_TABLES[endpoint]?.open ?? []]
		.flat()
		.filter(
			({ homes, needs }) =>
				(!homes || homes.includes(home)) &&
				(!needs || enabledModules.includes(needs)),
		);

const viewOf = (module: string, key: string): ViewConfig | undefined =>
	MODULES.find((mod) => mod.code === module)?.views.find(
		(view) => view.key === key,
	);

const columnsOf = (table: string) =>
	liveColumns(SCHEMA[table]?.columns as ColumnDef[] | undefined);

/** The module view of a table, so portal cells use the same labels and options as staff screens. */
function describingView(table: string): ViewConfig {
	return (
		MODULES.flatMap((mod) => mod.views).find(
			(view) => view.table === table && !view.custom,
		) ?? { key: table, table, label: table, singular: table }
	);
}

/** Columns of a portal page. A guardian first sees which child a row is about. */
export function portalFields(endpoint: string, home: string): TypedField[] {
	const spec = PORTAL_TABLES[endpoint];
	if (!spec) return [];
	const view = describingView(spec.table);
	const byName = new Map(
		columnsOf(spec.table).map((column) => [column.name, column]),
	);
	const child: PortalColumn[] =
		home === "/guardian"
			? [
					name(
						spec.table === "mod_wallets" ? "person_name" : "student_name",
						"Anak",
					),
				]
			: [];
	return [...child, ...spec.columns].flatMap((column) => {
		if (typeof column !== "string") {
			const kind =
				column.name === "has_voted"
					? "bool"
					: column.name === "transfer_status"
						? "enum"
						: "text";
			return typedField(
				{ ...view, fields: { [column.name]: { label: column.label } } },
				{ name: column.name, kind, required: false } as ColumnDef,
			);
		}
		const known = byName.get(column);
		return known ? typedField(view, known) : [];
	});
}

export interface PortalRequest {
	form: Omit<AddForm, "send" | "endpoint">;
	endpoint?: string;
	button: string;
	title: string;
	saved: string;
	fixed: Record<string, unknown>;
	/** What to say instead of opening the form when a field has nothing to pick from. */
	missing: Record<string, string>;
	/** Field to fill in by itself when its list holds one row. */
	single?: string;
}

/** The request a person may send from this page, or `null`. */
export function portalRequest(
	endpoint: string,
	home: string,
): PortalRequest | null {
	const add = [PORTAL_TABLES[endpoint]?.add ?? []]
		.flat()
		.find(({ homes }) => homes.includes(home));
	const source = add && viewOf(add.module, add.view);
	if (!add || !source) return null;
	const view: ViewConfig = {
		...source,
		module: add.module,
		fields: { ...source.fields, ...add.overrides },
		form: [{ title: add.title, fields: add.fields }],
	};
	return {
		form: {
			view,
			fields: formSections(view, columnsOf(view.table))
				.flatMap((section) => section.fields)
				.map((field) => ({ ...field, endpoint: add.lists?.[field.name] })),
		},
		endpoint: add.endpoint,
		button: add.button,
		title: add.title,
		saved: add.saved,
		fixed: add.fixed ?? {},
		missing: add.missing ?? {},
		single: add.single,
	};
}
