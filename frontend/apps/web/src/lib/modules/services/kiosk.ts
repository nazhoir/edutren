import type { ModuleUi } from "../types";
import { ADMIN } from "./common";

export const kiosk: ModuleUi = {
	code: "kiosk",
	label: "Anjungan Mandiri",
	icon: "monitor",
	description:
		"Layar di lobi atau gerbang: siswa dan pegawai menempelkan kartu untuk melihat saldo, jadwal hari ini, dan mencatat presensi.",
	views: [
		{
			key: "perangkat",
			table: "ksk_devices",
			label: "Perangkat",
			singular: "Perangkat",
			icon: "tablet",
			columns: [
				"name",
				"location",
				"features",
				"device_code",
				"last_seen_at",
				"status",
			],
			search: ["name"],
			filters: ["status"],
			...ADMIN,
			form: [
				{
					title: "Perangkat",
					description:
						"Setelah disimpan, buka alamat situs ini dengan akhiran /kiosk di perangkatnya, lalu masukkan kode pasangannya.",
					fields: ["name", "location", "features"],
				},
			],
			fields: {
				features: {
					label: "Yang bisa dilakukan di layar ini",
					kind: "choices",
					required: true,
					options: [
						{ value: "BALANCE", label: "Lihat saldo dompet" },
						{ value: "SCHEDULE", label: "Lihat jadwal hari ini" },
						{ value: "ATTENDANCE", label: "Catat datang dan pulang" },
					],
				},
				device_code: { label: "Kode pasangan" },
				last_seen_at: { label: "Terakhir menyala" },
			},
		},
	],
};
