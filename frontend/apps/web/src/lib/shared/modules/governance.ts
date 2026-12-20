import { enumLabel } from "../core/labels";
import type { ModuleUi } from "./types";

/** Peran penyetuju yang dikenal alur persetujuan (lihat `mod_approval_steps`). */
const APPROVER_ROLES = [
	"PRINCIPAL",
	"TREASURER",
	"INSTITUTION_ADMIN",
	"FOUNDATION_ADMIN",
	"HR",
].map((v) => ({ value: v, label: enumLabel(v) }));

/**
 * Label Indonesia untuk kode tahap/aksi approval, selaras `stage_label` di
 * `edutren-core`. Permintaan dari CRUD generik menyimpan aksi huruf kecil
 * (`edit`), sedangkan alur modul menyimpan kode huruf besar (`SK_REVIEW`);
 * keduanya dipetakan agar "Tahap" tidak tampil sebagai kode mentah.
 */
const STAGE_LABELS = [
	["SK_REVIEW", "SK pegawai"],
	["EXPENSE_CLAIM", "klaim biaya"],
	["LEAVE", "cuti"],
	["INVOICE_ADJUSTMENT", "penyesuaian tagihan"],
	["POS_VOID", "pembatalan penjualan"],
	["create", "penambahan data"],
	["edit", "perubahan data"],
	["delete", "penghapusan data"],
].map(([value, label]) => ({ value, label }));

export const GOVERNANCE_MODULES: ModuleUi[] = [
	{
		code: "approvals",
		label: "Persetujuan",
		icon: "check-circle",
		description:
			"Mesin persetujuan berjenjang lintas modul: klaim, cuti, SK, penyesuaian tagihan, pengadaan.",
		views: [
			{
				key: "kotak-masuk",
				table: "mod_approval_requests",
				label: "Kotak masuk",
				singular: "Permintaan",
				icon: "inbox",
				columns: [
					"created_at",
					"module_code",
					"stage",
					"current_step",
					"approver_role",
					"status",
				],
				custom: "approvals/inbox",
				read: "APPROVE",
				fields: {
					stage: { kind: "select", options: STAGE_LABELS },
					approver_role: { kind: "select", options: APPROVER_ROLES },
				},
			},
			{
				key: "permintaan",
				table: "mod_approval_requests",
				label: "Semua permintaan",
				singular: "Permintaan",
				icon: "list",
				columns: [
					"created_at",
					"stage",
					"module_code",
					"requester_id",
					"current_step",
					"approver_role",
					"status",
				],
				filters: ["status", "module_code", "category_id"],
				sort: { field: "created_at", dir: "desc" },
				readonly: true,
				read: "SELF_SERVICE",
				write: "APPROVE",
				fields: {
					stage: { kind: "select", options: STAGE_LABELS },
					approver_role: { kind: "select", options: APPROVER_ROLES },
				},
				detailPanel: "approvals/steps",
			},
			{
				key: "kategori",
				table: "mod_approval_categories",
				label: "Kategori & langkah",
				singular: "Kategori",
				icon: "settings",
				columns: ["code", "name", "min_amount_minor"],
				search: ["code", "name"],
				read: "MANAGE",
				write: "MANAGE",
				children: [
					{
						table: "mod_approval_steps",
						fk: "category_id",
						label: "Langkah",
						columns: ["step_order", "approver_role"],
						create: true,
					},
				],
			},
			{
				key: "langkah",
				table: "mod_approval_steps",
				label: "Langkah",
				singular: "Langkah",
				hidden: true,
				read: "MANAGE",
				write: "MANAGE",
				fields: {
					approver_role: {
						kind: "select",
						options: APPROVER_ROLES,
					},
				},
			},
		],
	},
	{
		code: "id_cards",
		label: "Kartu Identitas",
		icon: "id-card",
		description:
			"Desain kartu dua sisi, cetak massal, kartu digital, versi kartu, dan pencabutan.",
		views: [
			{
				key: "kartu",
				table: "mod_id_cards",
				label: "Kartu terbit",
				singular: "Kartu",
				icon: "id-card",
				columns: [
					"holder_name",
					"card_version",
					"card_uid",
					"issued_at",
					"valid_until",
					"status",
				],
				search: ["holder_name", "card_uid"],
				filters: ["status", "template_id"],
				readonly: true,
				read: ["HR_READ", "ACADEMIC_READ"],
				write: "HR_WRITE",
				detailPanel: "id_cards/preview",
			},
			{
				key: "desainer",
				table: "mod_id_card_templates",
				label: "Desainer kartu",
				singular: "Desain",
				icon: "palette",
				custom: "id_cards/designer",
				read: "HR_READ",
				write: "HR_WRITE",
			},
			{
				key: "cetak-massal",
				table: "mod_id_cards",
				label: "Cetak massal",
				singular: "Cetak",
				icon: "printer",
				custom: "id_cards/print",
				read: "HR_READ",
				write: "HR_WRITE",
			},
			{
				key: "templat",
				table: "mod_id_card_templates",
				label: "Templat",
				singular: "Templat",
				icon: "layout",
				columns: ["name", "size_code", "created_at"],
				search: ["name"],
				read: "HR_READ",
				write: "HR_WRITE",
				fields: {
					size_code: {
						kind: "select",
						options: [
							{ value: "CR80", label: "CR80 (85,6 × 54 mm)" },
							{ value: "A7", label: "A7 (74 × 105 mm)" },
							{ value: "CUSTOM", label: "Kustom" },
						],
					},
					front_json: { kind: "json", label: "Desain depan (JSON)" },
					back_json: { kind: "json", label: "Desain belakang (JSON)" },
				},
			},
		],
	},
	{
		code: "letters",
		label: "Surat & Persuratan",
		icon: "mail",
		description:
			"Templat & editor surat dengan kolom gabung, penomoran otomatis, ajuan surat dari portal siswa/wali/guru, surat masuk + disposisi, persetujuan, dan tanda tangan elektronik ber-QR.",
		views: [
			{
				key: "editor",
				table: "mod_letters",
				label: "Buat surat (editor)",
				singular: "Surat",
				icon: "edit",
				group: "Surat keluar",
				custom: "letters/editor",
				read: "LETTER_PROCESS",
				write: "LETTER_PROCESS",
			},
			{
				key: "surat",
				table: "mod_letters",
				label: "Surat keluar",
				singular: "Surat",
				icon: "send",
				group: "Surat keluar",
				columns: [
					"letter_number",
					"title",
					"recipient",
					"letter_date",
					"sign_document_id",
					"status",
				],
				search: ["letter_number", "title", "recipient"],
				filters: ["status", "template_id"],
				sort: { field: "letter_date", dir: "desc" },
				form: [
					{
						title: "Surat",
						description:
							"Nomor surat diberikan otomatis saat surat disetujui (format di menu Nomor induk → Surat).",
						fields: [
							"template_id",
							"title",
							"recipient",
							"classification_code",
							"letter_date",
							"body",
						],
					},
				],
				fields: {
					body: {
						kind: "richtext",
						rows: 10,
						label: "Isi surat",
						hint: "Kolom gabung: {{nama}}, {{nomor_induk}}, {{kelas}}, {{tanggal}}, {{keperluan}}.",
					},
					template_id: { label: "Templat" },
				},
				editBlocked: (r) =>
					r.status === "SIGNED" || r.status === "REVOKED"
						? "Surat bertanda tangan tidak dapat diubah."
						: r.status === "APPROVED"
							? "Surat yang sudah disetujui hanya dapat ditandatangani."
							: null,
				deleteBlocked: (r) =>
					r.status !== "DRAFT" ? "Hanya draf yang dapat dihapus." : null,
				read: "LETTER_PROCESS",
				write: "LETTER_PROCESS",
				detailPanel: "letters/preview",
				createLabel: "Buat surat",
			},
			{
				key: "templat",
				table: "ltr_templates",
				label: "Templat surat",
				singular: "Templat",
				icon: "layout",
				group: "Surat keluar",
				columns: [
					"name",
					"category",
					"classification_code",
					"signer_role",
					"requestable",
					"status",
				],
				filters: ["category", "status", "requestable"],
				search: ["name"],
				read: "LETTER_PROCESS",
				write: "LETTER_PROCESS",
				fields: {
					body: {
						kind: "textarea",
						rows: 10,
						label: "Isi templat",
						hint: "Gunakan kolom gabung {{nama}}, {{nomor_induk}}, {{kelas}}, {{tahun_ajaran}}, {{keperluan}}, {{tanggal}}.",
					},
					requestable: { label: "Bisa diajukan dari portal" },
					classification_code: { label: "Kode klasifikasi arsip" },
				},
				detailPanel: "letters/template-preview",
				createLabel: "Tambah templat",
			},
			{
				key: "ajuan",
				table: "ltr_requests",
				label: "Ajuan surat",
				singular: "Ajuan",
				icon: "inbox",
				group: "Layanan",
				columns: [
					"request_number",
					"created_at",
					"requester_kind",
					"requester_name",
					"template_id",
					"purpose",
					"needed_by",
					"status",
				],
				filters: ["status", "requester_kind", "template_id"],
				search: ["request_number", "requester_name", "purpose"],
				sort: { field: "created_at", dir: "desc" },
				read: "LETTER_PROCESS",
				write: "LETTER_PROCESS",
				fields: { student_id: { kind: "person", ref: "mod_students" } },
				createLabel: "Catat ajuan",
			},
			{
				key: "surat-masuk",
				table: "ltr_incoming",
				label: "Surat masuk",
				singular: "Surat masuk",
				icon: "mail",
				group: "Agenda",
				columns: [
					"agenda_number",
					"received_on",
					"sender",
					"subject",
					"nature",
					"status",
				],
				filters: ["status", "nature"],
				search: ["agenda_number", "sender", "subject", "letter_number"],
				sort: { field: "received_on", dir: "desc" },
				read: "LETTER_PROCESS",
				write: "LETTER_PROCESS",
				fields: {
					attachment_key: {
						kind: "file",
						accept: "application/pdf,image/*",
						label: "Scan surat",
					},
				},
				children: [
					{
						table: "ltr_dispositions",
						fk: "incoming_id",
						label: "Disposisi",
						columns: ["to_employee_id", "instruction", "due_on", "status"],
						create: true,
					},
				],
				createLabel: "Catat surat masuk",
			},
			{
				key: "disposisi",
				table: "ltr_dispositions",
				label: "Disposisi",
				singular: "Disposisi",
				icon: "send",
				group: "Agenda",
				columns: [
					"incoming_id",
					"to_employee_id",
					"instruction",
					"due_on",
					"status",
				],
				filters: ["status", "instruction"],
				sort: { field: "due_on", dir: "asc" },
				read: "LETTER_PROCESS",
				write: "LETTER_PROCESS",
				fields: {
					to_employee_id: {
						kind: "person",
						ref: "mod_employees",
						label: "Diteruskan kepada",
					},
				},
			},
		],
	},
	{
		code: "sign",
		label: "Tanda Tangan Elektronik",
		icon: "pen",
		description:
			"Penyegelan PDF SHA-256, QR verifikasi publik, dan pencabutan dokumen.",
		views: [
			{
				key: "dokumen",
				table: "mod_sign_documents",
				label: "Dokumen bertanda tangan",
				singular: "Dokumen",
				icon: "pen",
				columns: ["title", "signed_by", "signed_at", "sha256_hex", "status"],
				search: ["title", "sha256_hex"],
				filters: ["status"],
				read: "LETTER_PROCESS",
				write: "LETTER_PROCESS",
				form: [
					{
						title: "Dokumen",
						description:
							"Unggah PDF; sistem menghitung SHA-256 dan membubuhkan QR verifikasi.",
						fields: ["title", "pdf_bytes"],
					},
				],
				fields: {
					pdf_bytes: {
						kind: "file",
						accept: "application/pdf",
						label: "Berkas PDF",
						required: true,
						hidden: false,
					},
				},
				detailPanel: "sign/verification",
				editBlocked: () =>
					"Dokumen tersegel tidak dapat diubah; cabut lalu terbitkan ulang.",
				createLabel: "Tandatangani dokumen",
			},
		],
	},
];
