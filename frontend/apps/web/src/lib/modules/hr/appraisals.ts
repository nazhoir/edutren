import type { ModuleUi } from "../types";

export const appraisals: ModuleUi = {
	code: "appraisals",
	label: "Penilaian Kinerja",
	icon: "award",
	description:
		"Siklus penilaian kinerja guru (PKG), skor KPI, dan catatan supervisi.",
	views: [
		{
			key: "siklus",
			table: "mod_appraisal_cycles",
			label: "Siklus penilaian",
			singular: "Siklus",
			icon: "calendar",
			columns: ["name", "period", "status"],
			filters: ["status"],
			read: "HR_READ",
			write: "HR_WRITE",
			children: [
				{
					table: "mod_appraisals",
					fk: "cycle_id",
					label: "Penilaian",
					columns: ["employee_id", "kpi_score", "status"],
				},
			],
		},
		{
			key: "penilaian",
			table: "mod_appraisals",
			label: "Penilaian",
			singular: "Penilaian",
			icon: "award",
			columns: [
				"employee_id",
				"cycle_id",
				"kpi_score",
				"supervision_note",
				"status",
			],
			filters: ["status", "cycle_id"],
			fields: {
				employee_id: { kind: "person", ref: "mod_employees" },
				kpi_score: { min: 0, max: 100 },
			},
			read: "HR_READ",
			write: "HR_WRITE",
			editBlocked: (r) =>
				r.status === "FINAL" ? "Penilaian final terkunci." : null,
		},
	],
};
