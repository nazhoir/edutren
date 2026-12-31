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
	],
};
