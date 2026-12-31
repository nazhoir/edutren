import type { ModuleUi } from "../types";
import { ACADEMIC } from "./common";

export const attendance: ModuleUi = {
	code: "attendance",
	label: "Presensi",
	icon: "clock",
	description:
		"Presensi siswa dan GTK: QR, RFID, GPS dengan batas lokasi, sidik jari, manual, dan rekap.",
	views: [
		{
			key: "rekap",
			table: "mod_attendance",
			label: "Rekap harian",
			singular: "Rekap",
			icon: "grid",
			custom: "attendance/recap",
			...ACADEMIC,
		},
		{
			key: "catatan",
			table: "mod_attendance",
			label: "Catatan presensi",
			singular: "Presensi",
			icon: "clock",
			columns: [
				"attendance_date",
				"person_id",
				"person_type",
				"check_in",
				"check_out",
				"method",
				"status",
			],
			filters: ["status", "person_type", "method"],
			sort: { field: "attendance_date", dir: "desc" },
			form: [
				{
					title: "Presensi",
					fields: [
						"person_type",
						"person_id",
						"attendance_date",
						"method",
						"status",
						"check_in",
						"latitude",
						"longitude",
						"note",
					],
				},
			],
			fields: {
				person_type: {
					label: "Untuk",
					options: [
						{ value: "STUDENT", label: "Peserta didik" },
						{ value: "GTK", label: "Guru & pegawai" },
					],
				},
				person_id: {
					kind: "person",
					label: "Nama",
					refBy: {
						field: "person_type",
						tables: { STUDENT: "mod_students", GTK: "mod_employees" },
					},
				},
				latitude: { hint: "Wajib untuk metode GPS. Jaraknya diperiksa terhadap batas lokasi di Profil & lembaga." },
			},
			...ACADEMIC,
			editBlocked: () => null,
			createLabel: "Catat presensi",
		},
	],
};
