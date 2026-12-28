import type { ModuleUi } from "../types";

export const accounting: ModuleUi = {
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
				r.status === "POSTED" ? "Jurnal terposting tidak dapat dihapus." : null,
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
};
