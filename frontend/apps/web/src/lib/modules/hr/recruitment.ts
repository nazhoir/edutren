import type { ModuleUi } from "../types";
import { GENDER, MARITAL } from "./common";

export const recruitment: ModuleUi = {
	code: "recruitment",
	label: "Rekrutmen",
	icon: "user-plus",
	description:
		"Lowongan dan pelamar: seleksi berkas, wawancara, penawaran, konversi menjadi pegawai.",
	views: [
		{
			key: "pipeline",
			table: "mod_applicants",
			label: "Papan pelamar",
			singular: "Pelamar",
			icon: "kanban",
			custom: "recruitment/pipeline",
			read: "HR_READ",
			write: "HR_WRITE",
		},
		{
			key: "pelamar",
			table: "mod_applicants",
			label: "Daftar pelamar",
			singular: "Pelamar",
			icon: "user-plus",
			columns: ["full_name", "position", "source", "created_at", "stage"],
			search: ["full_name", "email", "position"],
			filters: ["stage", "position"],
			form: [
				{
					title: "Identitas",
					fields: [
						"nik",
						"full_name",
						"birth_place",
						"birth_date",
						"gender",
						"marital_status",
						"spouse_name",
					],
				},
				{
					title: "Lamaran",
					fields: ["position", "source", "email", "phone"],
				},
				{
					title: "Pendidikan & berkas",
					fields: [
						"highest_education",
						"last_school_name",
						"diploma_number",
						"diploma_key",
						"sd_diploma_key",
					],
				},
			],
			fields: {
				marital_status: { kind: "select", options: MARITAL },
				gender: { kind: "radio", options: GENDER },
				diploma_key: {
					kind: "file",
					purpose: "APPLICANT_ATTACHMENT",
					accept: "application/pdf",
				},
				sd_diploma_key: {
					kind: "file",
					purpose: "APPLICANT_ATTACHMENT",
					accept: "application/pdf",
					label: "Ijazah SD",
				},
			},
			read: "HR_READ",
			write: "HR_WRITE",
			sensitive: "Data pelamar (NIK, kontak) hanya untuk SDM.",
			createLabel: "Tambah pelamar",
		},
	],
};
