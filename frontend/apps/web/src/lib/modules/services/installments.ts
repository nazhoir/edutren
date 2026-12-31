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
				"total_minor",
				"installment_count",
				"first_due_on",
				"status",
			],
			search: ["title"],
			filters: ["status"],
			...FINANCE,
			// Bill references are filled from the bills screen (a soft cross-module reference).
			fields: { invoice_ref: { hidden: true } },
			form: [
				{
					title: "Rencana cicilan",
					description:
						"Total dibagi rata per bulan; sisa pembagian masuk ke angsuran terakhir.",
					fields: ["title", "payer_person_id", "total_minor", "installment_count", "first_due_on"],
				},
			],
			children: [
				{
					table: "ins_schedules",
					fk: "plan_id",
					label: "Jadwal angsuran",
					columns: ["seq", "due_on", "amount_minor", "paid_minor", "paid_at"],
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
			],
			readonly: true,
			sort: { field: "due_on", dir: "asc" },
			read: "FINANCE_READ",
		},
	],
};
