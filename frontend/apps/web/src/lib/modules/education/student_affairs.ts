import type { ModuleUi } from "../types";
import { ACADEMIC, NOT_COURSE } from "./common";

export const studentAffairs: ModuleUi = {
	code: "student_affairs",
	label: "Kesiswaan",
	icon: "flag",
	description:
		"Ekstrakurikuler, organisasi, prestasi, dan kegiatan siswa/santri/mahasiswa. Poin pelanggaran ada di modul Poin Pelanggaran & Pengasuhan.",
	units: [...NOT_COURSE],
	views: [
		{
			key: "ekskul",
			table: "saf_extracurriculars",
			label: "Ekstrakurikuler",
			singular: "Ekskul",
			icon: "trophy",
			columns: ["name", "coach_employee_id", "schedule_note"],
			search: ["name"],
			...ACADEMIC,
			description:
				"Isi data ekstrakurikuler dan tentukan pembinanya. Pembina lalu memilih siswa yang ikut dan mengisi nilainya.",
			fields: {
				coach_employee_id: {
					kind: "person",
					ref: "mod_employees",
					hint: "Pembina memilih peserta dan mengisi nilai lewat akunnya sendiri.",
				},
			},
			children: [
				{
					table: "saf_extracurricular_members",
					fk: "extracurricular_id",
					label: "Peserta",
					columns: ["student_id", "period_id"],
				},
				{
					table: "rpt_extracurricular_grades",
					fk: "extracurricular_id",
					label: "Nilai peserta",
					columns: ["student_id", "period_id", "predicate", "note"],
				},
			],
		},
		{
			key: "organisasi",
			table: "saf_student_orgs",
			label: "Organisasi",
			singular: "Organisasi",
			icon: "users",
			columns: ["name", "org_type", "period_label"],
			filters: ["org_type"],
			fields: {
				period_label: {
					required: false,
					placeholder: "Otomatis: tahun ajaran berjalan",
				},
			},
			...ACADEMIC,
		},
	],
};
