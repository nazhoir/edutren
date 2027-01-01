import type { ModuleUi } from "../types";

export const frontOffice: ModuleUi = {
	code: "front_office",
	label: "Buku Tamu",
	icon: "clipboard",
	description:
		"Pencatatan tamu yang datang, keperluan, pegawai yang dituju, dan waktu pulang.",
	views: [
		{
			key: "tamu",
			table: "fo_visitors",
			label: "Tamu",
			singular: "Tamu",
			icon: "user-plus",
			columns: [
				"visitor_name",
				"organization",
				"purpose",
				"host_name",
				"checked_in_at",
				"status",
			],
			search: ["visitor_name"],
			filters: ["status"],
			read: "LETTER_PROCESS",
			write: "LETTER_PROCESS",
			createLabel: "Catat tamu",
			form: [
				{
					title: "Tamu",
					fields: [
						"visitor_name",
						"organization",
						"phone",
						"purpose",
						"host_person_id",
						"host_name",
					],
				},
			],
		},
	],
};
