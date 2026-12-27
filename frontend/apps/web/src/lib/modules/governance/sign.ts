import type { ModuleUi } from "../types";

export const sign: ModuleUi = {
	code: "sign",
	label: "Tanda Tangan Elektronik",
	icon: "pen",
	description:
		"Penyegelan PDF SHA-256, QR verifikasi publik, dan pencabutan dokumen.",
	views: [
		{
			key: "dokumen",
			table: "mod_sign_documents",
			label: "Dokumen bertanda tangan",
			singular: "Dokumen",
			icon: "pen",
			columns: ["title", "signed_by", "signed_at", "sha256_hex", "status"],
			search: ["title", "sha256_hex"],
			filters: ["status"],
			read: "LETTER_PROCESS",
			write: "LETTER_PROCESS",
			form: [
				{
					title: "Dokumen",
					description:
						"Unggah PDF; sistem menghitung SHA-256 dan membubuhkan QR verifikasi.",
					fields: ["title", "pdf_bytes"],
				},
			],
			fields: {
				pdf_bytes: {
					kind: "file",
					accept: "application/pdf",
					label: "Berkas PDF",
					required: true,
					hidden: false,
				},
			},
			detailPanel: "sign/verification",
			custom: "sign/documents",
			editBlocked: () =>
				"Dokumen tersegel tidak dapat diubah; cabut lalu terbitkan ulang.",
			createLabel: "Tandatangani dokumen",
		},
	],
};
