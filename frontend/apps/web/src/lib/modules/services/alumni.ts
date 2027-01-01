import type { ModuleUi } from "../types";
import { ACADEMIC } from "./common";

export const alumni: ModuleUi = {
	code: "alumni",
	label: "Alumni & Tracer Study",
	icon: "graduation",
	description:
		"Direktori alumni dengan kabar karier untuk tracer study, serta lowongan, acara, dan kabar untuk alumni.",
	views: [
		{
			key: "alumni",
			table: "alm_alumni",
			label: "Alumni",
			singular: "Alumni",
			icon: "users",
			columns: [
				"full_name",
				"graduation_year",
				"career_status",
				"occupation",
				"city",
			],
			search: ["full_name"],
			filters: ["career_status", "status"],
			...ACADEMIC,
			form: [
				{
					title: "Data alumni",
					fields: [
						"person_id",
						"full_name",
						"graduation_year",
						"last_level",
						"phone",
						"email",
					],
				},
				{
					title: "Kabar karier",
					fields: ["career_status", "occupation", "employer", "city"],
				},
			],
		},
		{
			key: "kiriman",
			table: "alm_posts",
			label: "Lowongan & acara",
			singular: "Kiriman",
			icon: "megaphone",
			columns: [
				"kind",
				"title",
				"location",
				"starts_at",
				"closes_on",
				"status",
			],
			filters: ["kind", "status"],
			...ACADEMIC,
			form: [
				{
					title: "Kiriman",
					fields: [
						"kind",
						"title",
						"body",
						"location",
						"starts_at",
						"closes_on",
						"contact",
					],
				},
			],
		},
	],
};
