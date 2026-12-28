import type { ModuleUi } from "../types";

export const idCards: ModuleUi = {
	code: "id_cards",
	label: "Kartu Identitas",
	icon: "id-card",
	description:
		"Desain kartu dua sisi, cetak massal, kartu digital, versi kartu, dan pencabutan.",
	views: [
		{
			key: "kartu",
			table: "mod_id_cards",
			label: "Kartu terbit",
			singular: "Kartu",
			icon: "id-card",
			columns: [
				"holder_name",
				"card_version",
				"card_uid",
				"issued_at",
				"valid_until",
				"status",
			],
			search: ["holder_name", "card_uid"],
			filters: ["status", "template_id"],
			readonly: true,
			read: "HR_READ",
			write: "HR_WRITE",
			detailPanel: "id_cards/preview",
		},
		{
			key: "desainer",
			table: "mod_id_card_templates",
			label: "Desainer kartu",
			singular: "Desain",
			icon: "palette",
			custom: "id_cards/designer",
			read: "HR_READ",
			write: "HR_WRITE",
		},
		{
			key: "cetak-massal",
			table: "mod_id_cards",
			label: "Cetak massal",
			singular: "Cetak",
			icon: "printer",
			custom: "id_cards/print",
			read: "HR_READ",
			write: "HR_WRITE",
		},
		{
			key: "templat",
			table: "mod_id_card_templates",
			label: "Templat",
			singular: "Templat",
			icon: "layout",
			columns: ["name", "size_code", "created_at"],
			search: ["name"],
			read: "HR_READ",
			write: "HR_WRITE",
			fields: {
				size_code: {
					kind: "select",
					options: [
						{ value: "CR80", label: "CR80 (85,6 × 54 mm)" },
						{ value: "A7", label: "A7 (74 × 105 mm)" },
						{ value: "CUSTOM", label: "Kustom" },
					],
				},
				// Drawn in the card designer; the raw design means nothing to a reader.
				front_json: { hidden: true },
				back_json: { hidden: true },
			},
		},
	],
};
