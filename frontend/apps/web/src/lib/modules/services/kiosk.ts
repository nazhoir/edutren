import type { ModuleUi } from "../types";
import { ADMIN } from "./common";

export const kiosk: ModuleUi = {
	code: "kiosk",
	label: "Anjungan Mandiri",
	icon: "monitor",
	description:
		"Perangkat layar mandiri untuk cek saldo, jadwal, dan presensi kegiatan, lengkap dengan kode pasangan perangkat.",
	views: [
		{
			key: "perangkat",
			table: "ksk_devices",
			label: "Perangkat",
			singular: "Perangkat",
			icon: "tablet",
			columns: ["name", "location", "device_code", "last_seen_at", "status"],
			search: ["name"],
			filters: ["status"],
			...ADMIN,
			form: [{ title: "Perangkat", fields: ["name", "location"] }],
		},
	],
};
