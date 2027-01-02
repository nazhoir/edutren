import type { ModuleUi } from "../types";
import { ACADEMIC } from "./common";

export const industry: ModuleUi = {
	code: "industry",
	label: "Industri/DU-DI",
	icon: "briefcase",
	description:
		"Mitra DU/DI dan MoU, penempatan PKL, jurnal harian tervalidasi pembimbing, dan bursa kerja.",
	units: ["FORMAL", "NON_FORMAL"],
	views: [
		{
			key: "mitra",
			table: "ind_partners_dudi",
			label: "Mitra DU/DI",
			singular: "Mitra",
			icon: "building",
			columns: ["name", "sector", "mou_number", "mou_signed_on"],
			search: ["name", "sector"],
			...ACADEMIC,
			fields: {
				mou_document_key: { kind: "file", accept: "application/pdf" },
			},
			children: [
				{
					table: "ind_pkl_placements",
					fk: "partner_id",
					label: "Peserta PKL",
					columns: ["student_id", "starts_on", "ends_on", "status"],
				},
			],
		},
		{
			key: "pkl",
			table: "ind_pkl_placements",
			label: "Penempatan PKL",
			singular: "Penempatan",
			icon: "briefcase",
			columns: [
				"student_id",
				"partner_id",
				"starts_on",
				"ends_on",
				"mentor_name",
				"status",
			],
			filters: ["status", "partner_id"],
			...ACADEMIC,
			fields: { student_id: { kind: "person", ref: "mod_students" } },
			children: [
				{
					table: "ind_pkl_daily_journals",
					fk: "placement_id",
					label: "Jurnal harian",
					columns: ["journal_date", "activity", "status"],
					rowActions: true,
				},
			],
		},
		{
			key: "jurnal-pkl",
			table: "ind_pkl_daily_journals",
			label: "Jurnal PKL",
			description:
				"Kegiatan harian peserta PKL. Untuk menambah, buka Penempatan PKL lalu pakai tombol Catat jurnal pada pesertanya. Setelah dibaca pembimbing, tekan Validasi.",
			singular: "Jurnal",
			icon: "notebook",
			columns: [
				"journal_date",
				"placement_id",
				"activity",
				"validated_at",
				"status",
			],
			filters: ["status"],
			...ACADEMIC,
			fields: { photo_key: { kind: "file", accept: "image/*" } },
		},
		{
			key: "bkk",
			table: "ind_bkk_jobs",
			label: "Bursa kerja (BKK)",
			singular: "Lowongan",
			icon: "megaphone",
			columns: ["title", "company", "closes_on", "status"],
			filters: ["status"],
			search: ["title", "company"],
			...ACADEMIC,
		},
	],
};
