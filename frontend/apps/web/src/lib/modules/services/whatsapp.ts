import type { ModuleUi } from "../types";
import { ADMIN } from "./common";

export const whatsapp: ModuleUi = {
	code: "whatsapp",
	label: "Notifikasi WhatsApp",
	icon: "message",
	description:
		"Tahap rencana: pengaturan kabar WhatsApp dan templat pesan per peristiwa. Pengiriman belum tersambung.",
	views: [
		{
			key: "templat",
			table: "wa_templates",
			label: "Templat pesan",
			singular: "Templat",
			icon: "file-text",
			columns: ["event", "body", "status"],
			filters: ["event", "status"],
			...ADMIN,
			form: [{ title: "Templat pesan", fields: ["event", "body"] }],
		},
		{
			key: "pengaturan",
			table: "wa_settings",
			label: "Pengaturan",
			singular: "Pengaturan",
			icon: "settings",
			columns: [
				"sender_label",
				"notify_invoices",
				"notify_attendance",
				"notify_permits",
			],
			...ADMIN,
			form: [
				{
					title: "Pengaturan kabar",
					fields: [
						"sender_label",
						"notify_invoices",
						"notify_attendance",
						"notify_permits",
					],
				},
			],
		},
	],
};
