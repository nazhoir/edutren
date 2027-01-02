// Row actions for the tables of the finance modules. `app/actions.ts` decides which ones show.
import { money, reason, today } from "../../app/actionFields";
import type { RowAction } from "../../app/actions";
import { rupiah } from "../../shared/core/format";
import type { Row } from "../../shared/core/types";

/** What the wallet of the row still holds. */
const BALANCE = {
	read: (row: Row) => ({
		label: "Saldo dompet",
		minor: Number(row.balance_minor ?? 0),
	}),
};

/** What is still to be paid of a bill. */
const openMinor = (row: Row): number =>
	Number(row.total_minor ?? 0) - Number(row.paid_minor ?? 0);

export const FINANCE_ACTIONS: Record<string, RowAction[]> = {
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
			dialog: () => import("./screens/billing/PayBill.svelte"),
			fields: [],
		},
		{
			table: "mod_invoices",
			key: "installments",
			label: "Buat rencana cicilan",
			statusAction: false,
			tone: "neutral",
			from: ["UNPAID", "PARTIAL"],
			statusColumn: "status",
			module: "installments",
			request: { method: "post", path: "/api/v1/installments" },
			successMessage:
				"Rencana cicilan dibuat. Catat setiap pembayarannya di Cicilan & Tunggakan, atau lewat tagihan ini.",
			fields: [
				{
					name: "title",
					label: "Nama rencana",
					kind: "text",
					required: true,
					initial: (row) => `Cicilan ${String(row.title || row.invoice_number || "")}`.trim().slice(0, 200),
				},
				{
					...money("total_minor", "Total yang dicicil"),
					initial: openMinor,
					limit: { read: (row) => ({ label: "Sisa tagihan", minor: openMinor(row) }) },
				},
				{
					name: "installment_count",
					label: "Jumlah angsuran",
					kind: "number",
					required: true,
					initial: () => 3,
					hint: "1 sampai 60 angsuran, sebulan sekali. Sisa pembagian masuk ke angsuran terakhir.",
				},
				{
					name: "first_due_on",
					label: "Jatuh tempo pertama",
					kind: "date",
					required: true,
					initial: (row) => (String(row.due_on ?? "") > today() ? row.due_on : today()),
				},
			],
			toBody: (values, row) => {
				const count = Number(values.installment_count);
				return Number.isInteger(count) && count >= 1 && count <= 60
					? { body: { ...values, invoice_ref: row.id } }
					: { errors: { installment_count: "Isi 1 sampai 60." } };
			},
		},
		{
			table: "mod_invoices",
			key: "void",
			label: "Batalkan tagihan",
			statusAction: true,
			tone: "danger",
			from: ["UNPAID", "PARTIAL"],
			confirm:
				"Tagihan dibatalkan dan tidak dapat ditagih lagi. Tagihan yang sudah dibayar harus dikurangi lewat Koreksi tagihan.",
			statusColumn: "status",
			fields: [reason("Alasan pembatalan")],
		},
		{
			table: "mod_invoices",
			key: "credit-notes",
			label: "Koreksi tagihan",
			statusAction: false,
			tone: "neutral",
			from: ["PAID", "PARTIAL"],
			statusColumn: "status",
			fields: [
				{
					...money("amount_minor", "Nominal koreksi"),
					limit: {
						read: (row) => ({
							label: "Yang sudah dibayar",
							minor: Number(row.paid_minor ?? 0),
						}),
					},
				},
				reason("Alasan koreksi"),
			],
		},
		{
			table: "mod_invoices",
			key: "gateway-charge",
			label: "Buat tautan bayar online",
			statusAction: false,
			tone: "neutral",
			from: ["UNPAID", "PARTIAL"],
			statusColumn: "status",
			module: "payments",
			dialog: () => import("./screens/online/PaymentLink.svelte"),
			fields: [],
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
			dialog: () => import("./screens/receipts/PaymentReceipt.svelte"),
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
			dialog: () => import("./screens/receipts/PaymentReceipt.svelte"),
			fields: [],
		},
	],
	mod_invoice_payment_charges: [
		{
			table: "mod_invoice_payment_charges",
			key: "check",
			label: "Periksa status",
			statusAction: false,
			tone: "neutral",
			from: ["PENDING", "EXPIRED", "FAILED"],
			statusColumn: "status",
			request: { method: "post", path: "/api/v1/invoicing/online-payments/{id}/check" },
			confirm: "Tanyakan status terbaru pembayaran ini ke penyedianya?",
			successMessage: "Status pembayaran sudah disamakan dengan penyedianya.",
			fields: [],
		},
	],
	mod_payment_confirmations: [
		{
			table: "mod_payment_confirmations",
			key: "review",
			label: "Periksa",
			statusAction: true,
			tone: "primary",
			from: ["PENDING"],
			statusColumn: "status",
			dialog: () => import("./screens/transfers/ReviewTransfer.svelte"),
			fields: [],
		},
		{
			table: "mod_payment_confirmations",
			key: "proof",
			label: "Lihat bukti",
			statusAction: false,
			tone: "neutral",
			from: ["APPROVED", "REJECTED"],
			statusColumn: "status",
			permission: "FINANCE_READ",
			request: { method: "get", path: "/api/v1/invoicing/transfers/{id}/proof" },
			dialog: () => import("./screens/transfers/ReviewTransfer.svelte"),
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
			key: "freeze",
			label: "Bekukan",
			statusAction: true,
			tone: "danger",
			from: ["ACTIVE"],
			statusColumn: "status",
			confirm:
				"Dompet yang dibekukan tidak bisa dipakai membayar, diisi, atau dipindah dananya sampai dibuka lagi.",
			successMessage: "Dompet dibekukan.",
			request: { method: "post", path: "/api/v1/wallet/{id}/status" },
			fields: [reason()],
			toBody: ({ reason }) => ({ body: { status: "FROZEN", reason } }),
		},
		{
			table: "mod_wallets",
			key: "unfreeze",
			label: "Buka pembekuan",
			statusAction: true,
			tone: "primary",
			from: ["FROZEN"],
			statusColumn: "status",
			successMessage: "Dompet bisa dipakai lagi.",
			request: { method: "post", path: "/api/v1/wallet/{id}/status" },
			fields: [reason()],
			toBody: ({ reason }) => ({ body: { status: "ACTIVE", reason } }),
		},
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
				{ ...money(), limit: BALANCE },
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
				{
					...money("amount_minor", "Jumlah"),
					limit: {
						by: ["direction", "savings_id"],
						read: async (row, values) => {
							if (values.direction !== "TO_SPENDING") return BALANCE.read(row);
							if (!values.savings_id) return null;
							const { session } = await import("#lib");
							const pockets = await session.client.api<
								{ id: string; saved_minor: number }[]
							>(`/api/v1/wallet/${String(row.id)}/savings?limit=100`);
							const pocket = pockets.find(({ id }) => id === values.savings_id);
							return pocket
								? { label: "Isi tabungan", minor: Number(pocket.saved_minor) }
								: null;
						},
					},
				},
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
					hint: "4–6 angka. Mintalah pemilik dompet mengetiknya sendiri.",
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
					endpoint: (row) => `/api/v1/wallet/${String(row.id)}/mandate-guardians`,
					required: true,
					placeholder: "Pilih wali pemilik dompet",
					hint: "Hanya wali siswa pemilik dompet. Untuk pegawai atau siswa dewasa, pemiliknya sendiri.",
					emptyText:
						"Wali siswa ini belum dicatat. Tambah dulu di halaman data siswa, bagian wali.",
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
					endpoint: (row) => `/api/v1/wallet/${String(row.id)}/bills`,
					required: true,
					hint: (row) =>
						`Saldo dompet ${rupiah(Number(row.balance_minor ?? 0))}. Tagihan dilunasi sekaligus; bila saldonya kurang, bayar lewat Catat pembayaran pada tagihannya.`,
					emptyText: "Pemilik dompet ini tidak punya tagihan yang belum lunas di lembaga ini.",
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
};
