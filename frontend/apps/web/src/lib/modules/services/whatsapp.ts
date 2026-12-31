import type { ModuleUi } from "../types";
import { ADMIN } from "./common";

export const whatsapp: ModuleUi = {
	code: "whatsapp",
	label: "Notifikasi WhatsApp",
	icon: "message",
	description:
		"Kabar tagihan, presensi, izin, dan pengumuman lewat WhatsApp. Pengirimannya masih disiapkan.",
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
