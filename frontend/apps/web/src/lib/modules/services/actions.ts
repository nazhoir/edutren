// Row actions for the tables of the services modules. `app/actions.ts` decides which ones show.
import { money, statusFieldOf } from "../../app/actionFields";
import type { RowAction } from "../../app/actions";
import type { Row } from "../../shared/core/types";
import { CHANNEL_LABEL } from "../finance/billPayment";
import { PROOF_ACCEPT } from "../finance/transfers";

/** What is still to be paid of the amount in `column`. */
const left = (label: string, column: string) => ({
	read: (row: Row) => ({
		label,
		minor: Number(row[column] ?? 0) - Number(row.paid_minor ?? 0),
	}),
});

const ORDER_STATUS = {
	method: "post",
	path: "/api/v1/parent_shop/orders/{id}/status",
} as const;

export const SERVICES_ACTIONS: Record<string, RowAction[]> = {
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
			successMessage: "Pembayaran angsuran tercatat.",
			statusAction: false,
			tone: "primary",
			statusColumn: "status",
			hideWhen: (row) => Number(row.paid_minor ?? 0) >= Number(row.amount_minor ?? 0),
			fields: [
				{
					...money("amount_minor", "Jumlah dibayar"),
					initial: (row) => Number(row.amount_minor ?? 0) - Number(row.paid_minor ?? 0),
					limit: left("Sisa angsuran", "amount_minor"),
				},
				{
					name: "channel",
					label: "Dibayar lewat",
					kind: "radio",
					required: true,
					options: Object.entries(CHANNEL_LABEL).map(([value, label]) => ({ value, label })),
					initial: () => "CASH",
					hint: "Angsuran sebuah tagihan ikut tercatat di tagihannya, lengkap dengan kuitansi. Untuk membayar dari dompet, buka tagihannya.",
				},
				{
					name: "proof_file_key",
					label: "Bukti transfer",
					kind: "file",
					required: true,
					accept: PROOF_ACCEPT,
					purpose: "PAYMENT_PROOF",
					showWhen: { field: "channel", in: ["TRANSFER"] },
				},
				{
					name: "reference",
					label: "Nomor referensi",
					kind: "text",
					required: false,
					placeholder: "misalnya: nomor transfer",
					showWhen: { field: "channel", in: ["TRANSFER", "VA", "QRIS"] },
				},
			],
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
			fields: [{ ...money("amount_minor", "Jumlah dibayar"), limit: left("Sisa pinjaman", "principal_minor") }],
		},
	],
	shp_orders: [
		{
			table: "shp_orders",
			key: "ready",
			label: "Siap diambil",
			statusAction: true,
			tone: "primary",
			from: ["PENDING"],
			statusColumn: "status",
			confirm: "Wali mendapat kabar bahwa pesanannya bisa diambil.",
			successMessage: "Pesanan siap. Wali sudah dikabari.",
			request: ORDER_STATUS,
			fields: [],
			toBody: () => ({ body: { status: "READY" } }),
		},
		{
			table: "shp_orders",
			key: "deliver",
			label: "Serahkan",
			statusAction: true,
			tone: "primary",
			from: ["READY"],
			statusColumn: "status",
			successMessage: "Pesanan diserahkan dan pembayarannya tercatat.",
			request: ORDER_STATUS,
			fields: [
				{
					name: "payment_method",
					label: "Dibayar dengan",
					kind: "radio",
					required: true,
					options: [
						{ value: "CASH", label: "Tunai" },
						{ value: "TRANSFER", label: "Transfer" },
						{ value: "QRIS", label: "QRIS" },
					],
					initial: () => "CASH",
				},
			],
			toBody: (values) => ({ body: { ...values, status: "DELIVERED" } }),
		},
		{
			table: "shp_orders",
			key: "cancel",
			label: "Batalkan",
			statusAction: true,
			tone: "danger",
			from: ["PENDING", "READY"],
			statusColumn: "status",
			confirm: "Stok barangnya kembali dan wali mendapat kabar.",
			successMessage: "Pesanan dibatalkan.",
			request: ORDER_STATUS,
			fields: [],
			toBody: () => ({ body: { status: "CANCELLED" } }),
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
				{
					...statusFieldOf("status", "Status baru", [
						"CHECKED_IN",
						"CHECKED_OUT",
						"CANCELLED",
					]),
					allowed: (row) =>
						row.status === "BOOKED"
							? ["CHECKED_IN", "CANCELLED"]
							: ["CHECKED_OUT"],
				},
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
};
