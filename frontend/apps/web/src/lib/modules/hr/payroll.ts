import type { ModuleUi } from "../types";

export const payroll: ModuleUi = {
	code: "payroll",
	label: "Penggajian",
	icon: "banknote",
	description:
		"Periode gaji dengan cutoff, slip per pegawai (jam mengajar, pengganti, klaim, BPJS, PPh 21).",
	views: [
		{
			key: "periode",
			table: "mod_payroll_runs",
			label: "Periode gaji",
			singular: "Periode",
			icon: "calendar",
			columns: ["period", "cutoff_date", "status"],
			filters: ["status"],
			read: "FINANCE_READ",
			write: "FINANCE_WRITE",
			custom: undefined,
			detailPanel: "payroll/run-summary",
			children: [
				{
					table: "mod_payslips",
					fk: "run_id",
					label: "Slip gaji",
					columns: ["employee_id", "gross_minor", "pph21_minor", "net_minor"],
					rowActions: true,
				},
			],
			editBlocked: (r) =>
				r.status === "POSTED" ? "Periode terposting terkunci." : null,
			createLabel: "Buka periode",
		},
		{
			key: "slip",
			table: "mod_payslips",
			label: "Slip gaji",
			singular: "Slip gaji",
			icon: "file-text",
			columns: [
				"employee_id",
				"run_id",
				"base_minor",
				"teaching_hours",
				"gross_minor",
				"pph21_minor",
				"net_minor",
			],
			filters: ["run_id"],
			read: "FINANCE_READ",
			write: "FINANCE_WRITE",
			sensitive: "Data gaji bersifat rahasia; hanya keuangan dan pegawai ybs.",
			editBlocked: (r) => (r.run_id ? null : null),
			detailPanel: "payroll/payslip",
			readonly: true,
		},
		{
			key: "tarif",
			table: "mod_payroll_rate_configs",
			label: "Tarif honor & potongan",
			description:
				"Dasar hitungan slip gaji. Buat tarif baru setiap kali nilainya berubah; slip lama tetap memakai tarif lamanya.",
			singular: "Tarif",
			icon: "banknote",
			columns: [
				"effective_from",
				"effective_to",
				"source",
				"teaching_rate_minor",
				"substitute_rate_minor",
			],
			sort: { field: "effective_from", dir: "desc" },
			read: "FINANCE_READ",
			write: "MANAGE",
			form: [
				{
					title: "Masa berlaku",
					fields: ["effective_from", "effective_to", "source"],
				},
				{
					title: "Honor per jam",
					fields: ["teaching_rate_minor", "substitute_rate_minor"],
				},
				{
					title: "BPJS Kesehatan",
					fields: [
						"bpjs_kesehatan_employee_bp",
						"bpjs_kesehatan_employer_bp",
						"bpjs_kesehatan_cap_minor",
					],
				},
				{
					title: "BPJS Ketenagakerjaan",
					fields: [
						"bpjs_jht_employee_bp",
						"bpjs_jht_employer_bp",
						"bpjs_jp_employee_bp",
						"bpjs_jp_employer_bp",
						"bpjs_jp_cap_minor",
						"bpjs_jkk_employer_bp",
						"bpjs_jkm_employer_bp",
					],
				},
				{ title: "PPh 21", fields: ["default_ter_category"] },
				{
					title: "Tabel tarif efektif (TER)",
					description:
						"Salin dari tabel TER yang berlaku. Tanpa tabel ini, PPh 21 pada slip bernilai 0.",
					fields: [],
					repeater: {
						field: "ter_brackets",
						table: "mod_payroll_ter_brackets",
						fields: ["category", "lower_minor", "upper_minor", "rate_bp"],
						addLabel: "Tambah lapisan",
					},
				},
			],
			fields: {
				effective_from: { label: "Berlaku mulai" },
				effective_to: {
					label: "Sampai",
					hint: "Kosongkan bila belum ada batasnya.",
				},
				source: {
					label: "Dasar aturan",
					placeholder: "Mis. SK Yayasan tentang honor guru",
				},
				teaching_rate_minor: { label: "Mengajar" },
				substitute_rate_minor: { label: "Menggantikan guru lain" },
				default_ter_category: {
					label: "Kategori TER bawaan",
					hint: "Dipakai untuk pegawai yang kategorinya belum diisi.",
				},
			},
			children: [
				{
					table: "mod_payroll_ter_brackets",
					fk: "config_id",
					from: "brackets",
					label: "Tabel TER",
					columns: ["category", "lower_minor", "upper_minor", "rate_bp"],
				},
			],
			createLabel: "Buat tarif",
		},
	],
};
