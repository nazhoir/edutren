import type { ModuleUi } from "../types";
import { ACADEMIC } from "./common";

export const obe: ModuleUi = {
	code: "obe",
	label: "Kurikulum OBE",
	icon: "layers",
	description:
		"Capaian Pembelajaran Lulusan (CPL) per prodi, pemetaannya ke mata kuliah, dan ketercapaian per periode terhadap target.",
	units: ["HIGHER_ED"],
	views: [
		{
			key: "cpl",
			table: "obe_outcomes",
			label: "CPL",
			singular: "CPL",
			icon: "flag",
			columns: ["program_code", "code", "domain", "target_percent"],
			search: ["code"],
			filters: ["domain"],
			...ACADEMIC,
			form: [
				{
					title: "Capaian Pembelajaran Lulusan",
					fields: [
						"program_code",
						"code",
						"description",
						"domain",
						"target_percent",
					],
				},
			],
			children: [
				{
					table: "obe_course_maps",
					fk: "outcome_id",
					label: "Mata kuliah",
					columns: ["course_code", "contribution_percent"],
				},
				{
					table: "obe_attainments",
					fk: "outcome_id",
					label: "Ketercapaian",
					columns: ["period_label", "attained_percent"],
				},
			],
		},
		{
			key: "pemetaan",
			table: "obe_course_maps",
			label: "Pemetaan mata kuliah",
			singular: "Pemetaan",
			icon: "git-branch",
			columns: ["outcome_id", "course_code", "contribution_percent"],
			search: ["course_code"],
			...ACADEMIC,
			form: [
				{
					title: "Pemetaan CPL",
					description: "Total kontribusi satu CPL paling banyak 100%.",
					fields: ["outcome_id", "course_code", "contribution_percent"],
				},
			],
		},
		{
			key: "ketercapaian",
			table: "obe_attainments",
			label: "Ketercapaian",
			singular: "Ketercapaian",
			icon: "gauge",
			columns: ["outcome_id", "period_label", "attained_percent"],
			search: ["period_label"],
			...ACADEMIC,
			form: [
				{
					title: "Ketercapaian CPL",
					fields: ["outcome_id", "period_label", "attained_percent", "note"],
				},
			],
		},
	],
};
