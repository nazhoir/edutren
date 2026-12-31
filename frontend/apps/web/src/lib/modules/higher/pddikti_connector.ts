import type { ModuleUi } from "../types";
import { PDDIKTI_ENTITIES } from "./common";

export const pddiktiConnector: ModuleUi = {
	code: "pddikti_connector",
	label: "Konektor Neo Feeder",
	icon: "refresh",
	description:
		"Sinkron Neo Feeder / EMIS Pendis: konfigurasi bridge, pre-flight, job kirim/tarik, dan pemetaan ID.",
	units: ["HIGHER_ED"],
	views: [
		{
			key: "sinkronisasi",
			table: "pddikti_sync_jobs",
			label: "Dasbor sinkron",
			singular: "Sinkron",
			icon: "activity",
			custom: "pddikti/dashboard",
			read: "MANAGE",
			write: "MANAGE",
		},
		{
			key: "job",
			table: "pddikti_sync_jobs",
			label: "Riwayat sinkronisasi",
			singular: "Job",
			icon: "list",
			columns: [
				"created_at",
				"config_id",
				"direction",
				"total_rows",
				"error_rows",
				"transport_status",
				"status",
			],
			filters: ["status", "direction"],
			sort: { field: "created_at", dir: "desc" },
			read: "MANAGE",
			write: "MANAGE",
			// A job carries data rows, so it starts from its configuration ("Kirim data").
			create: false,
			detailPanel: "pddikti/job-errors",
			fields: {
				transport_status: {
					kind: "select",
					options: [
						{ value: "PENDING", label: "Belum dikirim" },
						{ value: "SENT", label: "Terkirim" },
						{ value: "FAILED", label: "Gagal dikirim" },
					],
				},
			},
		},
		{
			key: "konfigurasi",
			table: "pddikti_sync_configs",
			label: "Konfigurasi bridge",
			singular: "Konfigurasi",
			icon: "settings",
			columns: ["entity", "feeder_mode", "endpoint_url", "is_active"],
			filters: ["feeder_mode", "is_active"],
			read: "MANAGE",
			write: "MANAGE",
			fields: {
				entity: { kind: "select", options: PDDIKTI_ENTITIES },
				bridge_token_ciphertext: {
					kind: "password",
					label: "Token bridge",
					hint: "Disimpan terenkripsi AES-256-GCM; tidak pernah ditampilkan ulang.",
					hidden: false,
				},
			},
		},
		{
			key: "pemetaan",
			table: "pddikti_entity_mappings",
			label: "Pemetaan ID",
			singular: "Pemetaan",
			icon: "link",
			columns: ["entity", "local_uuid", "pddikti_uuid"],
			filters: ["entity"],
			readonly: true,
			read: "MANAGE",
			fields: { entity: { kind: "select", options: PDDIKTI_ENTITIES } },
		},
	],
};
