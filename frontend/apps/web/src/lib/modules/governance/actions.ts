// Row actions for the tables of the governance modules. `app/actions.ts` decides which ones show.
import {
	decision,
	isBlank,
	note,
	reason,
	statusFieldOf,
} from "../../app/actionFields";
import type { RowAction } from "../../app/actions";

export const GOVERNANCE_ACTIONS: Record<string, RowAction[]> = {
	// --- tiered approvals
	mod_approval_requests: [
		{
			table: "mod_approval_requests",
			key: "decide",
			label: "Putuskan",
			statusAction: true,
			tone: "primary",
			from: ["PENDING", "REVISION_REQUESTED"],
			statusColumn: "status",
			fields: [decision(), note()],
		},
		{
			table: "mod_approval_requests",
			key: "cancel",
			label: "Batalkan pengajuan",
			statusAction: true,
			tone: "danger",
			from: ["PENDING", "REVISION_REQUESTED"],
			confirm: "Pengajuan akan dibatalkan dan tidak dapat dilanjutkan.",
			statusColumn: "status",
			fields: [reason("Alasan pembatalan")],
		},
		{
			table: "mod_approval_requests",
			key: "resubmit",
			label: "Ajukan ulang",
			statusAction: true,
			tone: "primary",
			from: ["REVISION_REQUESTED"],
			statusColumn: "status",
			fields: [note("Perbaikan yang dilakukan")],
		},
	],
	mod_id_cards: [
		{
			table: "mod_id_cards",
			key: "revoke",
			label: "Cabut kartu",
			statusAction: true,
			tone: "danger",
			from: ["ACTIVE"],
			confirm: "Kartu tidak dapat dipakai lagi untuk absensi maupun dompet.",
			statusColumn: "status",
			fields: [reason("Alasan pencabutan")],
		},
	],
	mod_letters: [
		{
			table: "mod_letters",
			key: "sign",
			label: "Tandatangani surat",
			statusAction: true,
			tone: "primary",
			from: ["APPROVED"],
			confirm:
				"Untuk surat satu penanda tangan atau giliran aktif Anda. Bila surat melibatkan beberapa penanda tangan, gunakan tombol Ajukan TTD di Studio Surat.",
			statusColumn: "status",
			fields: [],
		},
	],
	ltr_dispositions: [
		{
			table: "ltr_dispositions",
			key: "status",
			label: "Perbarui status",
			statusAction: true,
			tone: "primary",
			from: ["SENT", "READ"],
			statusColumn: "status",
			fields: [
				statusFieldOf("status", "Status baru", ["READ", "DONE"], (r) =>
					r.status === "SENT" ? "READ" : "DONE",
				),
				{
					name: "response",
					label: "Tanggapan / hasil tindak lanjut",
					kind: "textarea",
					required: false,
					placeholder:
						"Ringkas hasil tindak lanjut bila menyelesaikan disposisi",
				},
			],
		},
	],
	mod_sign_documents: [
		{
			table: "mod_sign_documents",
			key: "revoke",
			label: "Cabut tanda tangan",
			statusAction: true,
			tone: "danger",
			from: ["SEALED"],
			confirm: "Dokumen yang sudah dicabut tidak dapat diverifikasi lagi.",
			statusColumn: "status",
			fields: [reason("Alasan pencabutan")],
		},
	],
	ltr_requests: [
		{
			table: "ltr_requests",
			key: "status",
			label: "Jawab ajuan",
			statusAction: true,
			tone: "primary",
			from: ["SUBMITTED", "PROCESSING", "APPROVED", "SIGNED"],
			statusColumn: "status",
			permission: "LETTER_PROCESS",
			successMessage: "Ajuan dijawab dan pemohon diberi tahu.",
			fields: [
				{
					...statusFieldOf("status", "Jawaban", [
						"PROCESSING",
						"DONE",
						"REJECTED",
					]),
					options: [
						{ value: "PROCESSING", label: "Sedang diproses" },
						{ value: "DONE", label: "Surat selesai" },
						{ value: "REJECTED", label: "Ditolak" },
					],
				},
				{
					name: "reply",
					label: "Pesan untuk pemohon",
					kind: "textarea",
					required: false,
					hint: "Tulis tempat mengambil surat, atau alasan bila ditolak.",
					initial: (row) => row.reply ?? "",
				},
			],
			toBody: (values) =>
				values.status === "REJECTED" && isBlank(values.reply)
					? { errors: { reply: "Tulis alasan penolakan agar pemohon tahu." } }
					: { body: values },
		},
	],
};
