import type { ModuleUi } from "./types";

const notVoid = (r: Record<string, unknown>) =>
	r.status === "PAID" || r.status === "VOID" || r.status === "CREDITED"
		? "Tagihan lunas/void tidak dapat diubah; gunakan credit note (BR-FIN-01)."
		: Number(r.paid_minor) > 0
			? "Tagihan yang sudah dibayar sebagian tidak dapat diubah."
			: null;

export const FINANCE_MODULES: ModuleUi[] = [
	{
		code: "invoicing",
		label: "Tagihan",
		icon: "receipt",
		description:
			"Tagihan SPP/syahriah/UKT, pembayaran tunai/VA/QRIS/dompet, void dan credit note ber-persetujuan.",
		views: [
			{
				key: "tagihan",
				table: "mod_invoices",
				label: "Tagihan",
				singular: "Tagihan",
				icon: "receipt",
				columns: [
					"invoice_number",
					"student_id",
					"title",
					"total_minor",
					"paid_minor",
					"due_on",
					"status",
				],
				search: ["invoice_number", "title"],
				filters: ["status", "channel"],
				sort: { field: "created_at", dir: "desc" },
				form: [
					{ title: "Penerima", fields: ["student_id"] },
					{
						title: "Tagihan",
						description: "Nomor tagihan dibuat otomatis saat disimpan.",
						fields: ["title", "due_on"],
					},
					{
						title: "Rincian tagihan",
						fields: [],
						repeater: {
							field: "items",
							table: "mod_invoice_ledgers",
							fields: ["label", "amount_minor"],
							min: 1,
							addLabel: "Tambah rincian",
							totals: [{ field: "amount_minor", label: "Total tagihan" }],
						},
					},
				],
				fields: {
					student_id: {
						kind: "person",
						ref: "mod_students",
						label: "Peserta didik",
						hint: "Cari dengan NIK, NIS, atau nama.",
					},
					title: {
						label: "Jenis tagihan",
						placeholder: "SPP Januari 2027",
						required: true,
					},
					due_on: { label: "Jatuh tempo", required: true },
				},
				editBlocked: notVoid,
				deleteBlocked: (r) =>
					Number(r.paid_minor) > 0 || r.status !== "UNPAID"
						? "Hanya tagihan belum dibayar tanpa pembayaran yang dapat dihapus; gunakan void."
						: null,
				read: "FINANCE_READ",
				write: "FINANCE_WRITE",
				children: [
					{
						table: "mod_invoice_ledgers",
						fk: "invoice_id",
						label: "Item tagihan",
						columns: ["label", "amount_minor"],
					},
					{
						table: "mod_invoice_payments",
						fk: "invoice_id",
						label: "Pembayaran",
						columns: [
							"receipt_number",
							"paid_at",
							"amount_minor",
							"channel",
							"reference",
						],
						rowActions: true,
					},
					{
						table: "mod_invoice_adjustments",
						fk: "invoice_id",
						label: "Penyesuaian",
						columns: ["kind", "amount_minor", "reason", "status"],
					},
				],
				createLabel: "Buat tagihan",
			},
			{
				key: "tagihan-massal",
				table: "mod_invoices",
				label: "Item tagihan",
				singular: "Item tagihan",
				icon: "layers",
				custom: "invoicing/billing-items",
				read: "FINANCE_READ",
				write: "FINANCE_WRITE",
			},
			{
				key: "pembayaran",
				table: "mod_invoice_payments",
				label: "Pembayaran",
				singular: "Pembayaran",
				icon: "banknote",
				readonly: true,
				columns: [
					"receipt_number",
					"paid_at",
					"invoice_id",
					"amount_minor",
					"channel",
					"reference",
					"paid_by_user_id",
				],
				fields: { receipt_number: { label: "Nomor kuitansi" } },
				filters: ["channel"],
				search: ["receipt_number", "reference"],
				sort: { field: "paid_at", dir: "desc" },
				read: "FINANCE_READ",
			},
			{
				key: "penyesuaian",
				table: "mod_invoice_adjustments",
				label: "Void & credit note",
				singular: "Penyesuaian",
				icon: "rotate",
				readonly: true,
				columns: [
					"invoice_id",
					"kind",
					"amount_minor",
					"reason",
					"status",
					"created_at",
				],
				filters: ["kind", "status"],
				read: "FINANCE_READ",
			},
			{
				key: "rincian",
				table: "mod_invoice_ledgers",
				label: "Rincian tagihan",
				singular: "Rincian",
				fields: {
					label: { label: "Uraian", placeholder: "SPP Januari" },
					amount_minor: { label: "Jumlah" },
				},
				hidden: true,
				readonly: true,
				read: "FINANCE_READ",
			},
		],
	},
	{
		code: "accounting",
		label: "Akuntansi",
		icon: "book",
		description:
			"Bagan akun, jurnal umum append-only dengan pembalikan, anggaran, dan laporan keuangan ISAK 35.",
		views: [
			{
				key: "jurnal",
				table: "mod_journals",
				label: "Jurnal umum",
				singular: "Jurnal",
				icon: "book-open",
				columns: [
					"journal_number",
					"journal_date",
					"description",
					"status",
					"reversed_by_journal_id",
				],
				search: ["journal_number", "description"],
				filters: ["status"],
				sort: { field: "created_at", dir: "desc" },
				custom: undefined,
				form: [
					{
						title: "Jurnal",
						description: "Nomor jurnal dibuat otomatis saat disimpan.",
						fields: ["journal_date", "description"],
					},
					{
						title: "Baris jurnal",
						description:
							"Isi debit atau kredit pada tiap baris. Jumlah debit dan kredit harus sama.",
						fields: [],
						repeater: {
							field: "lines",
							table: "mod_journal_lines",
							fields: ["account_id", "debit_minor", "credit_minor"],
							min: 2,
							addLabel: "Tambah baris",
							totals: [
								{ field: "debit_minor", label: "Debit" },
								{ field: "credit_minor", label: "Kredit" },
							],
							balanced: true,
						},
					},
				],
				fields: {
					journal_date: {
						required: true,
						label: "Tanggal jurnal",
						initial: "CURRENT_DATE",
					},
					description: { required: true },
				},
				editBlocked: (r) =>
					r.status === "POSTED"
						? "Jurnal terposting bersifat append-only; koreksi dengan Balik jurnal."
						: null,
				deleteBlocked: (r) =>
					r.status === "POSTED"
						? "Jurnal terposting tidak dapat dihapus."
						: null,
				read: "FINANCE_READ",
				write: "FINANCE_WRITE",
				children: [
					{
						table: "mod_journal_lines",
						fk: "journal_id",
						label: "Baris jurnal",
						columns: ["account_id", "debit_minor", "credit_minor"],
					},
				],
				createLabel: "Buat jurnal",
			},
			{
				key: "akun",
				table: "mod_accounts",
				label: "Bagan akun",
				singular: "Akun",
				icon: "list",
				columns: ["code", "name", "category"],
				search: ["code", "name"],
				filters: ["category"],
				sort: { field: "code", dir: "asc" },
				read: "FINANCE_READ",
				write: "FINANCE_WRITE",
				archivable: true,
				deleteBlocked: () =>
					"Akun yang sudah dipakai jurnal hanya dapat diarsipkan.",
			},
			{
				key: "akun-otomatis",
				table: "mod_journal_account_mappings",
				label: "Akun jurnal otomatis",
				singular: "Akun jurnal otomatis",
				icon: "link",
				custom: "accounting/mappings",
				read: "FINANCE_READ",
				write: "FINANCE_WRITE",
			},
			{
				key: "anggaran",
				table: "mod_budgets",
				label: "Anggaran (RAPBS)",
				singular: "Pos anggaran",
				icon: "pie",
				columns: ["name", "period", "amount_minor"],
				search: ["name"],
				read: "FINANCE_READ",
				write: "FINANCE_WRITE",
			},
			{
				key: "laporan",
				table: "mod_journals",
				label: "Laporan keuangan",
				singular: "Laporan",
				icon: "chart",
				custom: "accounting/reports",
				read: "FINANCE_READ",
			},
			{
				key: "baris-jurnal",
				table: "mod_journal_lines",
				label: "Baris jurnal",
				singular: "Baris jurnal",
				hidden: true,
				read: "FINANCE_READ",
				write: "FINANCE_WRITE",
				fields: { account_id: { kind: "entity", span: 2 } },
			},
		],
	},
	{
		code: "expenses",
		label: "Pengeluaran",
		icon: "wallet-card",
		description:
			"Pengajuan penggantian biaya pegawai dengan nota, persetujuan berjenjang, dan pembayaran/ganti lewat gaji.",
		views: [
			{
				key: "klaim",
				table: "mod_expense_claims",
				label: "Klaim biaya",
				singular: "Klaim",
				icon: "wallet-card",
				columns: [
					"created_at",
					"employee_id",
					"amount_minor",
					"note",
					"receipt_number",
					"status",
				],
				search: ["note", "receipt_number"],
				filters: ["status"],
				sort: { field: "created_at", dir: "desc" },
				form: [
					{
						title: "Klaim",
						description: "Klaim dicatat atas nama akun yang sedang dipakai.",
						fields: ["amount_minor", "receipt_number", "receipt_key", "note"],
					},
				],
				fields: {
					employee_id: { kind: "person", ref: "mod_employees" },
					receipt_key: {
						kind: "file",
						purpose: "EXPENSE_RECEIPT",
						accept: "image/*,application/pdf",
						label: "Foto nota",
						hint: "Maksimal 5 MB. Nota yang sudah pernah diklaim diberi tanda.",
					},
				},
				editBlocked: (r) =>
					r.status !== "PENDING"
						? "Klaim yang sudah diputuskan tidak dapat diubah."
						: null,
				read: "FINANCE_READ",
				write: "SELF_SERVICE",
				createLabel: "Ajukan klaim",
			},
		],
	},
	{
		code: "wallet",
		label: "Tabungan",
		icon: "wallet",
		description:
			"Dompet cashless kartu/QR/sidik jari, batas harian, PIN, tabungan bertarget, dan mandat auto-debit wali.",
		views: [
			{
				key: "dompet",
				table: "mod_wallets",
				label: "Dompet",
				singular: "Dompet",
				icon: "wallet",
				columns: [
					"person_id",
					"person_type",
					"balance_minor",
					"daily_limit_minor",
					"spent_today_minor",
					"card_uid",
					"status",
				],
				search: ["card_uid"],
				filters: ["status", "person_type"],
				fields: {
					person_type: {
						options: [
							{ value: "STUDENT", label: "Peserta didik" },
							{ value: "GTK", label: "Guru & pegawai" },
						],
					},
					person_id: {
						kind: "person",
						label: "Pemilik",
						refBy: {
							field: "person_type",
							tables: { STUDENT: "student_persons", GTK: "employee_persons" },
						},
					},
					card_uid: {
						hint: "Tempel kartu pada pembaca RFID untuk mengisi otomatis.",
					},
				},
				form: [
					{ title: "Pemilik dompet", fields: ["person_type", "person_id"] },
					{ title: "Pengaturan", fields: ["card_uid", "daily_limit_minor"] },
				],
				read: "FINANCE_READ",
				write: "FINANCE_WRITE",
				children: [
					{
						table: "mod_wallet_transactions",
						fk: "wallet_id",
						label: "Riwayat transaksi",
						columns: ["created_at", "tx_type", "amount_minor", "reference"],
					},
					{
						table: "mod_savings",
						fk: "wallet_id",
						label: "Tabungan",
						columns: ["name", "target_minor", "saved_minor"],
					},
					{
						table: "mod_wallet_mandates",
						fk: "wallet_id",
						label: "Mandat auto-debit",
						columns: [
							"guardian_person_id",
							"period_limit_minor",
							"active",
							"expires_at",
						],
						rowActions: true,
					},
				],
				deleteBlocked: () =>
					"Dompet tidak dapat dihapus; bekukan bila tidak dipakai.",
				createLabel: "Buka dompet",
			},
			{
				key: "loket",
				table: "mod_wallets",
				label: "Loket isi saldo",
				singular: "Loket",
				icon: "store",
				custom: "wallet/counter",
				read: "FINANCE_READ",
				write: "FINANCE_WRITE",
			},
			{
				key: "transaksi",
				table: "mod_wallet_transactions",
				label: "Transaksi",
				singular: "Transaksi",
				icon: "list",
				readonly: true,
				columns: [
					"created_at",
					"wallet_id",
					"tx_type",
					"amount_minor",
					"reference",
				],
				filters: ["tx_type"],
				search: ["reference"],
				sort: { field: "created_at", dir: "desc" },
				read: "FINANCE_READ",
			},
			{
				key: "tabungan",
				table: "mod_savings",
				label: "Tabungan",
				singular: "Tabungan",
				icon: "piggy",
				columns: ["name", "wallet_id", "target_minor", "saved_minor"],
				search: ["name"],
				read: "FINANCE_READ",
				write: "FINANCE_WRITE",
				children: [
					{
						table: "mod_savings_withdrawals",
						fk: "savings_id",
						label: "Penarikan",
						columns: ["created_at", "amount_minor", "status"],
					},
				],
			},
			{
				key: "penarikan",
				table: "mod_savings_withdrawals",
				label: "Penarikan tabungan",
				singular: "Penarikan",
				icon: "banknote",
				columns: [
					"created_at",
					"savings_id",
					"amount_minor",
					"status",
					"authorized_by",
				],
				filters: ["status"],
				readonly: true,
				read: "FINANCE_READ",
				write: "FINANCE_WRITE",
			},
			{
				key: "mandat",
				table: "mod_wallet_mandates",
				label: "Mandat auto-debit",
				singular: "Mandat",
				icon: "repeat",
				columns: [
					"wallet_id",
					"guardian_person_id",
					"period_limit_minor",
					"active",
					"expires_at",
					"revoked_at",
				],
				filters: ["active"],
				readonly: true,
				read: "FINANCE_READ",
				write: "FINANCE_WRITE",
			},
		],
	},
];
