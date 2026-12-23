import { enumLabel } from "../core/labels";
import type { ModuleUi } from "./types";

/** Approver roles known to the approval flow (see `mod_approval_steps`). */
const APPROVER_ROLES = [
	"PRINCIPAL",
	"TREASURER",
	"INSTITUTION_ADMIN",
	"FOUNDATION_ADMIN",
	"HR",
].map((v) => ({ value: v, label: enumLabel(v) }));

/**
 * Indonesian labels for approval stage/action codes, in line with `stage_label` in
 * `edutren-core`. Requests from generic CRUD store a lowercase action
 * (`edit`), while module flows store uppercase codes (`SK_REVIEW`);
 * both are mapped so "Tahap" does not show as a raw code.
 */
/** What a request asks for, in the words the approver reads. */
export const STAGE_LABELS = [
	["SK_REVIEW", "SK pegawai"],
	["EXPENSE_CLAIM", "klaim biaya"],
	["REVIEW", "klaim biaya"],
	["LEAVE", "cuti"],
	["ADJUSTMENT", "penyesuaian tagihan"],
	["INVOICE_ADJUSTMENT", "penyesuaian tagihan"],
	["POS_VOID", "pembatalan penjualan"],
	["VOID", "pembatalan penjualan"],
	["create", "penambahan data"],
	["edit", "perubahan data"],
	["delete", "penghapusan data"],
].map(([value, label]) => ({ value, label }));

/** The same words on their own in a table cell. */
const STAGE_OPTIONS = STAGE_LABELS.map(({ value, label = "" }) => ({
	value,
	label: label.charAt(0).toUpperCase() + label.slice(1),
}));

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
					stage: { kind: "select", options: STAGE_OPTIONS },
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
					stage: { kind: "select", options: STAGE_OPTIONS },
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
				form: [
					{ title: "Kategori", fields: ["code", "name", "min_amount_minor"] },
					{
						title: "Langkah persetujuan",
						description:
							"Permintaan diperiksa berurutan dari langkah paling atas.",
						fields: [],
						repeater: {
							field: "steps",
							table: "mod_approval_steps",
							fields: ["approver_role"],
							min: 1,
							addLabel: "Tambah langkah",
						},
					},
				],
				children: [
					{
						table: "mod_approval_steps",
						fk: "category_id",
						label: "Langkah",
						columns: ["step_order", "approver_role"],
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
				read: "HR_READ",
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
					// Drawn in the card designer; the raw design means nothing to a reader.
					front_json: { hidden: true },
					back_json: { hidden: true },
				},
			},
		],
	},
	{
		code: "letters",
		label: "Persuratan & Perizinan",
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
					approval_request_id: { hidden: true },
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
				description:
					"Buat kerangka surat agar tidak mengetik ulang dari nol. Isi kode klasifikasi, jabatan penandatangan, dan kerangka teks; untuk mengatur kop, margin, multi-penandatangan, dan posisi QR gunakan Studio Surat.",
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
				form: [
					{
						title: "Identitas templat",
						description:
							"Templat aktif muncul saat membuat surat di Studio Surat dan (bila diizinkan) saat pengguna mengajukan surat.",
						fields: [
							"name",
							"category",
							"classification_code",
							"signer_role",
							"body",
							"requestable",
							"requires_approval",
							"status",
						],
					},
				],
				fields: {
					name: {
						label: "Nama templat",
						placeholder: "Contoh: Surat Keterangan Siswa Aktif",
						hint: "Nama singkat yang mudah dikenali saat memilih templat.",
					},
					category: {
						label: "Kategori surat",
						hint: "Menentukan jenis surat dan pola penomoran otomatis bila diatur.",
					},
					classification_code: {
						label: "Kode klasifikasi arsip",
						placeholder: "Contoh: KET, UND, SK, atau 421.2",
						hint: "Kode pendek arsip yang dipakai pada nomor surat.",
					},
					signer_role: {
						label: "Jabatan penandatangan",
						placeholder: "Contoh: Kepala Sekolah",
						hint: "Jabatan utama yang menandatangani surat dari templat ini.",
					},
					body: {
						kind: "textarea",
						rows: 10,
						label: "Isi templat",
						placeholder:
							"Contoh: Yang bertanda tangan di bawah ini menerangkan bahwa {nama_penerima}...",
						hint: "Variabel yang didukung: {nama_penerima}, {jabatan_penerima}, {alamat_penerima}, {nomor_surat}, {tanggal_surat}, {perihal}, {lampiran}, {kode_surat}, {nama_organisasi}, {nama_penandatangan}.",
					},
					requestable: {
						label: "Bisa diajukan dari portal",
						hint: "Aktifkan bila siswa, wali, atau pegawai boleh mengajukan surat ini.",
					},
					requires_approval: {
						label: "Perlu persetujuan",
						hint: "Aktifkan bila ajuan wajib disetujui pejabat sebelum diterbitkan.",
					},
					status: {
						hint: "Hanya templat Aktif yang muncul di Studio Surat dan Ajuan surat.",
					},
				},
				detailPanel: "letters/template-preview",
				createLabel: "Tambah templat",
			},
			{
				key: "ajuan",
				table: "ltr_requests",
				label: "Ajuan surat",
				singular: "Ajuan",
				description:
					"Permohonan surat dari portal siswa, wali, dan guru, atau yang dicatat petugas. Pilih Jawab ajuan untuk memberi tahu pemohon.",
				icon: "inbox",
				group: "Layanan",
				columns: [
					"created_at",
					"requester_name",
					"requester_kind",
					"student_id",
					"template_id",
					"purpose",
					"needed_by",
					"status",
				],
				filters: ["status", "requester_kind", "template_id"],
				search: ["requester_name", "purpose"],
				sort: { field: "created_at", dir: "desc" },
				read: "LETTER_PROCESS",
				write: "LETTER_PROCESS",
				form: [
					{
						title: "Ajuan surat",
						description:
							"Pilih satu akun pemohon; nama pemohon diambil otomatis dari akun tersebut.",
						fields: [
							"template_id",
							"requester_kind",
							"requester_user_id",
							"purpose",
							"needed_by",
							"note",
						],
					},
				],
				fields: {
					request_number: { hidden: true },
					requester_user_id: {
						kind: "entity",
						ref: "core_users",
						required: true,
						label: "Akun pemohon",
						hint: "Pilih satu akun pengguna; nama pemohon diisi otomatis oleh sistem.",
					},
					requester_name: { hidden: true },
					student_id: { readonly: true, label: "Untuk siswa" },
					letter_id: { hidden: true },
					status: { hidden: true },
					reply: { readonly: true, label: "Jawaban petugas" },
					purpose: {
						label: "Keperluan",
						placeholder: "Contoh: Persyaratan beasiswa semester genap",
					},
				},
				createLabel: "Catat ajuan",
			},
			{
				key: "surat-masuk",
				table: "ltr_incoming",
				label: "Surat masuk",
				singular: "Surat masuk",
				description:
					"Catat surat dari pihak luar. Bila surat perlu segera diteruskan, aktifkan pilihan disposisi di bawah formulir agar tidak perlu berpindah halaman.",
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
				form: [
					{
						title: "Surat masuk",
						fields: [
							"agenda_number",
							"received_on",
							"letter_number",
							"letter_date",
							"sender",
							"subject",
							"nature",
							"attachment_key",
						],
					},
				],
				fields: {
					agenda_number: {
						label: "Nomor agenda",
						placeholder: "Contoh: 012/SM/XII/2026",
					},
					letter_number: {
						hidden: false,
						required: true,
						label: "Nomor surat pengirim",
						placeholder: "Contoh: 045/DISDIK/XII/2026",
					},
					sender: {
						label: "Pengirim",
						placeholder: "Contoh: Dinas Pendidikan Kota",
					},
					subject: {
						label: "Perihal",
						placeholder: "Contoh: Undangan rapat koordinasi komite",
						hint: "Ringkasan isi atau perihal utama surat masuk.",
					},
					attachment_key: {
						kind: "file",
						purpose: "LETTER_ATTACHMENT",
						accept: "application/pdf,image/*",
						label: "Scan surat",
					},
					status: { hidden: true },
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
				description:
					"Status disposisi dikelola otomatis oleh sistem: dimulai dari Terkirim saat dibuat, lalu diperbarui lewat tombol Perbarui status menjadi Dibaca atau Selesai.",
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
				form: [
					{
						title: "Disposisi",
						description:
							"Status awal diatur otomatis sebagai Terkirim oleh sistem.",
						fields: [
							"incoming_id",
							"to_employee_id",
							"instruction",
							"due_on",
							"note",
						],
					},
				],
				fields: {
					to_employee_id: {
						kind: "person",
						ref: "mod_employees",
						label: "Diteruskan kepada",
					},
					status: { hidden: true },
					response: { hidden: true },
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
				custom: "sign/documents",
				editBlocked: () =>
					"Dokumen tersegel tidak dapat diubah; cabut lalu terbitkan ulang.",
				createLabel: "Tandatangani dokumen",
			},
		],
	},
];
