import type { ModuleUi } from "../types";

export const repository: ModuleUi = {
	code: "repository",
	label: "Repositori",
	icon: "archive",
	description:
		"Repositori karya ilmiah (skripsi, tesis, disertasi) dengan OAI-PMH Dublin Core dan akses per bab.",
	units: ["HIGHER_ED"],
	views: [
		{
			key: "karya",
			table: "repo_items",
			label: "Karya ilmiah",
			singular: "Karya",
			icon: "archive",
			columns: ["title", "item_type", "authors", "status"],
			search: ["title", "authors", "keywords"],
			filters: ["status", "item_type"],
			read: "ACADEMIC_READ",
			write: "CONTENT_PUBLISH",
			fields: {
				thesis_id: { kind: "entity", ref: "pt_theses" },
			},
			children: [
				{
					table: "repo_item_files",
					fk: "item_id",
					label: "Berkas per bab",
					columns: ["chapter", "access_level", "embargo_until"],
				},
			],
		},
		{
			key: "berkas",
			table: "repo_item_files",
			label: "Berkas",
			singular: "Berkas",
			hidden: true,
			read: "ACADEMIC_READ",
			write: "CONTENT_PUBLISH",
			fields: { file_key: { kind: "file", accept: "application/pdf" } },
		},
	],
};
