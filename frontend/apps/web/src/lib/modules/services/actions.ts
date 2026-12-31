// Row actions for the tables of the services modules. `app/actions.ts` decides which ones show.
import { money, statusFieldOf } from "../../app/actionFields";
import type { RowAction } from "../../app/actions";
import type { Row } from "../../shared/core/types";

/** What is still to be paid of the amount in `column`. */
const left = (label: string, column: string) => ({
	read: (row: Row) => ({
		label,
		minor: Number(row[column] ?? 0) - Number(row.paid_minor ?? 0),
	}),
});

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
			statusAction: false,
			tone: "primary",
			statusColumn: "status",
			fields: [{ ...money("amount_minor", "Jumlah dibayar"), limit: left("Sisa angsuran", "amount_minor") }],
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
};
