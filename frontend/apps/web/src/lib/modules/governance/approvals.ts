import type { ModuleUi } from "../types";
import { APPROVER_ROLES, STAGE_OPTIONS } from "./common";

export const approvals: ModuleUi = {
	code: "approvals",
	label: "Persetujuan",
	icon: "check-circle",
	description:
		"Mesin persetujuan berjenjang lintas modul: klaim, cuti, SK, penyesuaian tagihan, pengadaan.",
	views: [
		{
			key: "kotak-masuk",
			table: "mod_approval_requests",
			label: "Kotak masuk",
			singular: "Permintaan",
			icon: "inbox",
			columns: [
				"created_at",
				"module_code",
				"stage",
				"current_step",
				"approver_role",
				"status",
			],
			custom: "approvals/inbox",
			read: "APPROVE",
			fields: {
				stage: { kind: "select", options: STAGE_OPTIONS },
				approver_role: { kind: "select", options: APPROVER_ROLES },
			},
		},
		{
			key: "permintaan",
			table: "mod_approval_requests",
			label: "Semua permintaan",
			singular: "Permintaan",
			icon: "list",
			columns: [
				"created_at",
				"stage",
				"module_code",
				"requester_id",
				"current_step",
				"approver_role",
				"status",
			],
			filters: ["status", "module_code", "category_id"],
			sort: { field: "created_at", dir: "desc" },
			readonly: true,
			read: "SELF_SERVICE",
			write: "APPROVE",
			fields: {
				stage: { kind: "select", options: STAGE_OPTIONS },
				approver_role: { kind: "select", options: APPROVER_ROLES },
			},
			detailPanel: "approvals/steps",
		},
		{
			key: "kategori",
			table: "mod_approval_categories",
			label: "Kategori & langkah",
			singular: "Kategori",
			icon: "settings",
			columns: ["code", "name", "min_amount_minor"],
			search: ["code", "name"],
			read: "MANAGE",
			write: "MANAGE",
			form: [
				{ title: "Kategori", fields: ["code", "name", "min_amount_minor"] },
				{
					title: "Langkah persetujuan",
					description:
						"Permintaan diperiksa berurutan dari langkah paling atas.",
					fields: [],
					repeater: {
						field: "steps",
						table: "mod_approval_steps",
						fields: ["approver_role"],
						min: 1,
						addLabel: "Tambah langkah",
					},
				},
			],
			children: [
				{
					table: "mod_approval_steps",
					fk: "category_id",
					label: "Langkah",
					columns: ["step_order", "approver_role"],
				},
			],
		},
		{
			key: "langkah",
			table: "mod_approval_steps",
			label: "Langkah",
			singular: "Langkah",
			hidden: true,
			read: "MANAGE",
			write: "MANAGE",
			fields: {
				approver_role: {
					kind: "select",
					options: APPROVER_ROLES,
				},
			},
		},
	],
};
