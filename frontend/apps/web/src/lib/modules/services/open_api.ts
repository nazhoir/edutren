import type { ModuleUi } from "../types";
import { ADMIN, WEBHOOK_EVENTS } from "./common";

export const openApi: ModuleUi = {
	code: "open_api",
	label: "API & Webhook",
	icon: "link",
	description:
		"Langganan webhook untuk menyambungkan aplikasi lain milik lembaga, beserta antrean dan riwayat kirimannya.",
	views: [
		{
			key: "webhook",
			table: "oapi_webhooks",
			label: "Webhook",
			singular: "Webhook",
			icon: "link",
			columns: ["name", "target_url", "events", "status"],
			search: ["name"],
			filters: ["status"],
			...ADMIN,
			form: [{ title: "Webhook", fields: ["name", "target_url", "events"] }],
			fields: {
				target_url: {
					kind: "url",
					placeholder: "https://aplikasi.sekolah.sch.id/webhook",
					hint: "Harus diawali https dan bukan alamat jaringan lokal.",
				},
				events: {
					kind: "choices",
					label: "Kirim saat",
					required: true,
					options: WEBHOOK_EVENTS,
				},
			},
			children: [
				{
					table: "oapi_deliveries",
					fk: "webhook_id",
					label: "Kiriman",
					columns: [
						"event",
						"status",
						"attempts",
						"response_code",
						"last_error",
						"created_at",
					],
				},
			],
		},
		{
			key: "kiriman",
			table: "oapi_deliveries",
			label: "Kiriman",
			singular: "Kiriman",
			icon: "send",
			columns: [
				"webhook_id",
				"event",
				"status",
				"attempts",
				"last_error",
				"created_at",
			],
			filters: ["status"],
			readonly: true,
			read: "MANAGE",
		},
	],
};
