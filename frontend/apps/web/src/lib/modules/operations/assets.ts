import type { ModuleUi } from "../types";

export const assets: ModuleUi = {
	code: "assets",
	label: "Aset & Pemeliharaan",
	icon: "building",
	description:
		"Register aset, penyusutan, peminjaman, tiket kerusakan, dan penghapusan aset.",
	views: [
		{
			key: "aset",
			table: "mod_assets",
			label: "Daftar aset",
			singular: "Aset",
			icon: "building",
			columns: [
				"asset_code",
				"name",
				"acquired_at",
				"purchase_minor",
				"useful_life_months",
				"status",
			],
			search: ["asset_code", "name"],
			filters: ["status"],
			form: [
				{ title: "Identitas aset", fields: ["asset_code", "name"] },
				{
					title: "Perolehan",
					fields: ["acquired_at", "purchase_minor", "useful_life_months"],
				},
			],
			fields: {
				asset_code: {
					hint: "Dicetak pada label QR. Kosongkan agar nomor berikutnya dipakai.",
				},
			},
			read: ["ASSET_MANAGE", "FINANCE_READ"],
			write: "ASSET_MANAGE",
			deleteBlocked: () =>
				"Aset tidak dihapus; gunakan Hapuskan agar riwayat tetap ada.",
			detailPanel: "assets/depreciation",
			children: [
				{
					table: "mod_asset_tickets",
					fk: "asset_id",
					label: "Tiket pemeliharaan",
					columns: ["created_at", "note", "status"],
					rowActions: true,
				},
				{
					table: "mod_asset_loans",
					fk: "asset_id",
					label: "Peminjaman",
					columns: ["borrower", "due_at", "returned_at", "status"],
					rowActions: true,
				},
			],
			createLabel: "Tambah aset",
		},
		{
			key: "tiket",
			table: "mod_asset_tickets",
			label: "Tiket pemeliharaan",
			singular: "Tiket",
			icon: "wrench",
			columns: ["created_at", "asset_id", "note", "status"],
			filters: ["status"],
			search: ["note"],
			read: ["ASSET_MANAGE", "FINANCE_READ"],
			write: "ASSET_MANAGE",
		},
		{
			key: "peminjaman",
			table: "mod_asset_loans",
			label: "Peminjaman aset",
			singular: "Peminjaman",
			icon: "repeat",
			columns: ["asset_id", "borrower", "due_at", "returned_at", "status"],
			filters: ["status"],
			search: ["borrower"],
			read: ["ASSET_MANAGE", "FINANCE_READ"],
			write: "ASSET_MANAGE",
		},
	],
};
