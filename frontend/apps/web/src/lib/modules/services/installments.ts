import type { ModuleUi } from "../types";
import { FINANCE } from "./common";

export const installments: ModuleUi = {
	code: "installments",
	label: "Cicilan & Tunggakan",
	icon: "calendar",
	description:
		"Rencana cicilan tagihan dengan jadwal angsuran bulanan otomatis, pencatatan bayar angsuran, dan daftar tunggakan.",
	views: [
		{
			key: "rencana",
			table: "ins_plans",
			label: "Rencana cicilan",
			singular: "Rencana cicilan",
			icon: "list",
			columns: [
				"title",
				"invoice_ref",
				"payer_person_id",
				"total_minor",
				"installment_count",
				"first_due_on",
				"status",
			],
			search: ["title"],
			filters: ["status"],
			...FINANCE,
			// Set from the bill itself, which knows what is still open.
			fields: { invoice_ref: { label: "Tagihan", hidden: true } },
			form: [
				{
					title: "Rencana cicilan",
					description:
						"Untuk cicilan di luar tagihan. Mencicil tagihan: buka tagihannya, lalu pilih Buat rencana cicilan. Total dibagi rata per bulan; sisa pembagian masuk ke angsuran terakhir.",
					fields: ["title", "payer_person_id", "total_minor", "installment_count", "first_due_on"],
				},
			],
			children: [
				{
					table: "ins_schedules",
					fk: "plan_id",
					label: "Jadwal angsuran",
					columns: ["seq", "due_on", "amount_minor", "paid_minor", "paid_at", "channel", "reference", "proof_file_key"],
					orderBy: "seq",
					rowActions: true,
				},
			],
		},
		{
			key: "angsuran",
			table: "ins_schedules",
			label: "Jadwal angsuran",
			singular: "Angsuran",
			icon: "clock",
			columns: [
				"plan_id",
				"seq",
				"due_on",
				"amount_minor",
				"paid_minor",
				"paid_at",
				"channel",
				"proof_file_key",
			],
			readonly: true,
			sort: { field: "due_on", dir: "asc" },
			read: "FINANCE_READ",
		},
	],
};
