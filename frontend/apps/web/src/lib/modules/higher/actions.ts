// Row actions for the tables of the higher modules. `app/actions.ts` decides which ones show.
import { note, statusFieldOf, syncJobBody } from "../../app/actionFields";
import type { RowAction } from "../../app/actions";

export const HIGHER_ACTIONS: Record<string, RowAction[]> = {
	jrn_peer_reviews: [
		{
			table: "jrn_peer_reviews",
			key: "complete",
			label: "Isi hasil tinjauan",
			statusAction: false,
			tone: "primary",
			statusColumn: "status",
			hideWhen: (row) => Boolean(row.completed_at),
			request: {
				method: "post",
				path: "/api/v1/journal/submissions/{id}/reviews/{review_id}/complete",
				params: (row) => ({ id: row.submission_id, review_id: row.id }),
			},
			fields: [
				statusFieldOf("recommendation", "Rekomendasi", [
					"ACCEPT",
					"MINOR_REVISION",
					"MAJOR_REVISION",
					"REJECT",
				]),
				{
					name: "comments",
					label: "Catatan reviewer",
					kind: "textarea",
					required: false,
				},
			],
		},
	],
	qa_ptk_actions: [
		{
			table: "qa_ptk_actions",
			key: "verify",
			label: "Verifikasi",
			statusAction: false,
			tone: "primary",
			statusColumn: "status",
			hideWhen: (row) => Boolean(row.verified_at),
			request: { method: "post", path: "/api/v1/qa/ptk/{id}/verify" },
			fields: [
				{
					name: "verified_by",
					label: "Nama auditor",
					kind: "text",
					required: true,
				},
			],
		},
	],
	jrn_submissions: [
		{
			table: "jrn_submissions",
			key: "status",
			label: "Ubah status naskah",
			statusAction: true,
			tone: "primary",
			statusColumn: "status",
			fields: [
				statusFieldOf("status", "Status", [
					"SUBMITTED",
					"UNDER_REVIEW",
					"ACCEPTED",
					"REJECTED",
					"PUBLISHED",
				]),
			],
		},
		{
			table: "jrn_submissions",
			key: "reviews",
			label: "Tugaskan reviewer",
			statusAction: true,
			from: ["SUBMITTED", "UNDER_REVIEW"],
			tone: "neutral",
			statusColumn: "status",
			request: {
				method: "post",
				path: "/api/v1/journal/submissions/{id}/reviews",
			},
			fields: [
				{
					name: "reviewer_ref",
					label: "Nama reviewer",
					kind: "text",
					required: true,
				},
				{
					name: "due_on",
					label: "Batas waktu",
					kind: "date",
					required: false,
				},
			],
		},
	],
	lppm_grants: [
		{
			table: "lppm_grants",
			key: "status",
			label: "Ubah status hibah",
			statusAction: true,
			tone: "primary",
			statusColumn: "status",
			fields: [
				statusFieldOf("status", "Status", [
					"PROPOSED",
					"REVIEWED",
					"APPROVED",
					"CONTRACTED",
					"MONEV",
					"CLOSED",
					"REJECTED",
				]),
				{ ...note("Catatan peninjau"), name: "review_note" },
			],
		},
	],
	lppm_campus_activities: [
		{
			table: "lppm_campus_activities",
			key: "status",
			label: "Ubah status kegiatan",
			statusAction: true,
			tone: "primary",
			statusColumn: "status",
			fields: [
				statusFieldOf("status", "Status", ["PROPOSED", "APPROVED", "DONE"]),
			],
		},
	],
	pddikti_sync_configs: [
		{
			table: "pddikti_sync_configs",
			key: "job",
			label: "Kirim data",
			statusAction: false,
			tone: "primary",
			statusColumn: "status",
			hideWhen: (row) => row.is_active === false,
			successMessage:
				"Data diperiksa. Buka Riwayat sinkronisasi untuk melihat hasilnya dan mengirimkannya.",
			request: { method: "post", path: "/api/v1/pddikti/jobs" },
			fields: [
				{
					name: "sheet",
					label: "Data",
					kind: "textarea",
					required: true,
					placeholder: "Salin dari Excel, lalu tempel di sini.",
					hint: "Baris pertama berisi nama kolom, baris berikutnya berisi data.",
				},
			],
			toBody: syncJobBody,
		},
	],
	pddikti_sync_jobs: [
		{
			table: "pddikti_sync_jobs",
			key: "dispatch",
			label: "Kirim ke Neo Feeder",
			statusAction: true,
			tone: "primary",
			// `status` is the check of the rows; the delivery itself is `transport_status`.
			from: ["PENDING", "FAILED"],
			statusColumn: "transport_status",
			hideWhen: (row) =>
				row.direction !== "PUSH" || row.preflight_passed === false,
			fields: [],
		},
	],
	qa_ami_cycles: [
		{
			table: "qa_ami_cycles",
			key: "status",
			label: "Ubah status siklus",
			statusAction: true,
			tone: "primary",
			statusColumn: "status",
			fields: [
				statusFieldOf("status", "Status", ["PLANNED", "RUNNING", "CLOSED"]),
			],
		},
	],
	qa_ami_findings: [
		{
			table: "qa_ami_findings",
			key: "status",
			label: "Ubah status temuan",
			statusAction: true,
			tone: "primary",
			statusColumn: "status",
			fields: [
				statusFieldOf("status", "Status", ["OPEN", "IN_PROGRESS", "CLOSED"]),
			],
		},
		{
			table: "qa_ami_findings",
			key: "ptk",
			label: "Tambah tindakan koreksi",
			statusAction: false,
			tone: "neutral",
			statusColumn: "status",
			request: { method: "post", path: "/api/v1/qa/findings/{id}/ptk" },
			fields: [
				{
					name: "action",
					label: "Tindakan",
					kind: "textarea",
					required: true,
				},
				{
					name: "evidence_key",
					label: "Bukti",
					kind: "file",
					accept: ".pdf,image/*",
					required: false,
				},
			],
		},
	],
	qa_spme_accreditations: [
		{
			table: "qa_spme_accreditations",
			key: "status",
			label: "Ubah status akreditasi",
			statusAction: true,
			tone: "primary",
			statusColumn: "status",
			fields: [
				statusFieldOf("status", "Status", ["DRAFT", "SUBMITTED", "ASSESSED"]),
			],
		},
	],
	repo_items: [
		{
			table: "repo_items",
			key: "status",
			label: "Ubah status karya",
			statusAction: true,
			tone: "primary",
			statusColumn: "status",
			fields: [
				statusFieldOf("status", "Status", ["DRAFT", "PUBLISHED", "WITHDRAWN"], undefined, "repo_items"),
			],
		},
		{
			table: "repo_items",
			key: "files",
			label: "Tambah berkas",
			statusAction: false,
			tone: "neutral",
			statusColumn: "status",
			request: { method: "post", path: "/api/v1/repository/items/{id}/files" },
			fields: [
				{
					name: "chapter",
					label: "Bagian",
					kind: "text",
					required: true,
					placeholder: "Mis. Bab 1 atau Lampiran",
				},
				{
					name: "file_key",
					label: "Berkas",
					kind: "file",
					accept: ".pdf",
					required: true,
				},
				statusFieldOf(
					"access_level",
					"Siapa yang boleh membuka",
					["PUBLIC", "CAMPUS", "EMBARGOED"],
					() => "CAMPUS",
				),
				{
					name: "embargo_until",
					label: "Ditutup sampai",
					kind: "date",
					required: false,
					hint: "Hanya untuk berkas yang diembargo.",
				},
			],
		},
	],
};
