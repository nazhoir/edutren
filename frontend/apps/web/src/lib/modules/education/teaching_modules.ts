import type { ModuleUi } from "../types";
import { ACADEMIC, SCHOOLS } from "./common";

export const teachingModules: ModuleUi = {
	code: "teaching_modules",
	label: "Modul Ajar & AI",
	icon: "sparkles",
	description:
		"Modul ajar pembelajaran mendalam per jadwal dengan generator AI, telaah kepala sekolah, dan terbit ke kelas LMS.",
	units: [...SCHOOLS],
	views: [
		{
			key: "modul",
			table: "cur_teaching_modules",
			label: "Modul ajar",
			singular: "Modul ajar",
			icon: "file-text",
			columns: ["title", "study_group_id", "subject", "status"],
			search: ["title", "subject"],
			filters: ["status", "study_group_id"],
			...ACADEMIC,
			fields: {
				content: {
					kind: "parts",
					label: "Isi modul",
					parts: [
						{ name: "tujuan", label: "Tujuan pembelajaran" },
						{ name: "profil_pelajar", label: "Profil pelajar", rows: 2 },
						{
							name: "pertanyaan_pemantik",
							label: "Pertanyaan pemantik",
							rows: 2,
						},
						{ name: "pendahuluan", label: "Kegiatan pendahuluan" },
						{ name: "inti", label: "Kegiatan inti", rows: 6 },
						{ name: "penutup", label: "Kegiatan penutup" },
						{ name: "asesmen", label: "Asesmen" },
						{ name: "media", label: "Media dan sumber belajar", rows: 2 },
					],
				},
			},
			detailPanel: "teaching_modules/preview",
			editBlocked: (r) =>
				r.status === "PUBLISHED"
					? "Modul ini sudah terbit. Ubah materinya di kelas e-learning."
					: r.status && r.status !== "DRAFT"
						? "Modul yang sudah diajukan terkunci. Pilih Kembalikan ke draf untuk mengubahnya."
						: null,
			createLabel: "Buat modul ajar",
		},
		{
			key: "generator-ai",
			table: "cur_teaching_modules",
			label: "Generator AI",
			singular: "Generator",
			icon: "sparkles",
			custom: "teaching_modules/ai",
			...ACADEMIC,
		},
	],
};
