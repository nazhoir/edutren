import type { ModuleUi } from "../types";
import { ACADEMIC, NOT_COURSE } from "./common";

export const discipline: ModuleUi = {
	code: "discipline",
	label: "Poin Pelanggaran & Pengasuhan",
	icon: "flag",
	description:
		"Catatan pelanggaran dan prestasi untuk sekolah, pesantren, dan perguruan tinggi: poin, sanksi atau takzir, status penanganan, surat peringatan, dan rujukan ke BK. Siswa dan wali melihat poinnya di portal.",
	units: [...NOT_COURSE],
	views: [
		{
			key: "poin",
			table: "saf_discipline_points",
			label: "Catatan poin",
			singular: "Catatan",
			icon: "flag",
			columns: [
				"recorded_on",
				"student_id",
				"category",
				"points",
				"sanction",
				"status",
			],
			filters: ["status", "category"],
			search: ["category"],
			sort: { field: "recorded_on", dir: "desc" },
			...ACADEMIC,
			fields: {
				student_id: { kind: "person", ref: "mod_students" },
				points: {
					hint: "0 sampai 100. Prestasi dicatat dengan kategori prestasi.",
				},
				sanction: { label: "Sanksi atau takzir" },
				note: { label: "Uraian" },
			},
			createLabel: "Catat pelanggaran",
		},
		{
			key: "sp",
			table: "saf_warning_letters",
			label: "Surat peringatan",
			singular: "SP",
			icon: "alert",
			columns: ["issued_on", "student_id", "level", "reason"],
			filters: ["level"],
			...ACADEMIC,
			fields: {
				student_id: { kind: "person", ref: "mod_students" },
				signed_document_key: { kind: "file" },
			},
		},
	],
};
