import type { ModuleUi } from "../types";

export const expenses: ModuleUi = {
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
};
