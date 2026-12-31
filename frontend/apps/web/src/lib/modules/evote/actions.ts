// Row actions for the tables of the evote modules. `app/actions.ts` decides which ones show.
import { statusFieldOf } from "../../app/actionFields";
import type { RowAction } from "../../app/actions";

/** An election only moves forward. */
const NEXT: Record<string, string[]> = {
	DRAFT: ["OPEN"],
	OPEN: ["CLOSED"],
	CLOSED: ["PUBLISHED"],
};
const STEP_NOTE: Record<string, string> = {
	DRAFT: "Setelah dibuka, calon dan waktunya tidak bisa diubah lagi.",
	OPEN: "Setelah ditutup, tidak ada suara yang bisa masuk lagi.",
	CLOSED: "Setelah diumumkan, siswa pemilih melihat hasilnya.",
};

export const EVOTE_ACTIONS: Record<string, RowAction[]> = {
	saf_evote_elections: [
		{
			table: "saf_evote_elections",
			key: "status",
			label: "Lanjutkan tahap",
			from: Object.keys(NEXT),
			statusAction: true,
			tone: "primary",
			statusColumn: "status",
			fields: [
				{
					...statusFieldOf("status", "Status baru", [
						"OPEN",
						"CLOSED",
						"PUBLISHED",
					]),
					allowed: (row) => NEXT[String(row.status)] ?? [],
					hint: (row) => STEP_NOTE[String(row.status)] ?? "",
				},
			],
		},
		{
			table: "saf_evote_elections",
			key: "voters",
			label: "Isi daftar pemilih",
			successMessage: "Daftar pemilih bertambah.",
			statusAction: true,
			from: ["DRAFT", "OPEN"],
			tone: "neutral",
			statusColumn: "status",
			request: { method: "post", path: "/api/v1/evote/elections/{id}/voters" },
			fields: [
				{
					name: "study_group_id",
					label: "Kelas",
					kind: "entity",
					ref: "edu_study_groups",
					required: false,
					hint: "Kosongkan kelas dan siswa untuk mendaftarkan semua siswa aktif.",
				},
				{
					name: "student_id",
					label: "Atau satu siswa",
					kind: "person",
					ref: "mod_students",
					required: false,
				},
			],
		},
		{
			table: "saf_evote_elections",
			key: "edit",
			label: "Ubah pemilihan",
			statusAction: true,
			from: ["DRAFT"],
			tone: "neutral",
			statusColumn: "status",
			request: { method: "patch", path: "/api/v1/evote/elections/{id}" },
			fields: [
				{
					name: "title",
					label: "Nama pemilihan",
					kind: "text",
					required: true,
					initial: (row) => row.title,
				},
				{
					name: "starts_at",
					label: "Mulai",
					kind: "datetime",
					required: true,
					initial: (row) => row.starts_at,
				},
				{
					name: "ends_at",
					label: "Selesai",
					kind: "datetime",
					required: true,
					initial: (row) => row.ends_at,
				},
			],
		},
		{
			table: "saf_evote_elections",
			key: "delete",
			label: "Hapus pemilihan",
			statusAction: true,
			from: ["DRAFT"],
			tone: "danger",
			statusColumn: "status",
			confirm: "Calon dan daftar pemilihnya ikut terhapus.",
			successMessage: "Pemilihan dihapus.",
			request: { method: "delete", path: "/api/v1/evote/elections/{id}" },
			fields: [],
		},
	],
};
