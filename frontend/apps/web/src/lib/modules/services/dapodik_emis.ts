import type { ModuleUi } from "../types";
import { ADMIN, SCHOOLS } from "./common";

export const dapodikEmis: ModuleUi = {
	code: "dapodik_emis",
	label: "Konektor Dapodik & EMIS",
	icon: "refresh",
	description:
		"Tahap rencana: pengaturan penyamaan data siswa, GTK, dan rombel dengan Dapodik dan EMIS. Sinkronisasi belum tersambung.",
	units: [...SCHOOLS],
	views: [
		{
			key: "pengaturan",
			table: "dpd_settings",
			label: "Pengaturan",
			singular: "Pengaturan",
			icon: "settings",
			columns: [
				"npsn",
				"nsm",
				"sync_students",
				"sync_employees",
				"sync_study_groups",
			],
			...ADMIN,
			form: [
				{
					title: "Pengaturan sinkronisasi",
					fields: [
						"npsn",
						"nsm",
						"sync_students",
						"sync_employees",
						"sync_study_groups",
					],
				},
			],
		},
	],
};
