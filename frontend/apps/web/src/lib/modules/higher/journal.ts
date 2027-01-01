import type { ModuleUi } from "../types";

export const journal: ModuleUi = {
	code: "journal",
	// K-53 P2-4: "Jurnal Ilmiah" (campus publications) is no longer shortened to "Jurnal" so it
	// is not confused with the accounting "Jurnal umum" (mod_journals).
	label: "Publikasi Ilmiah",
	icon: "book",
	description:
		"Jurnal kampus gaya OJS: terbitan, naskah, penilaian tanpa nama, keputusan editor, dan publikasi.",
	units: ["HIGHER_ED"],
	views: [
		{
			key: "naskah-papan",
			table: "jrn_submissions",
			label: "Papan naskah",
			singular: "Naskah",
			icon: "kanban",
			custom: "journal/board",
			read: "ACADEMIC_READ",
			write: "ACADEMIC_WRITE",
		},
		{
			key: "naskah",
			table: "jrn_submissions",
			label: "Daftar naskah",
			singular: "Naskah",
			icon: "file-text",
			columns: ["title", "author_name", "journal_id", "submitted_at", "status"],
			search: ["title", "author_name"],
			filters: ["status", "journal_id"],
			read: "ACADEMIC_READ",
			write: "ACADEMIC_WRITE",
			fields: {
				abstract: { kind: "textarea", rows: 6 },
				author_email: { kind: "email" },
			},
			children: [
				{
					table: "jrn_peer_reviews",
					fk: "submission_id",
					label: "Review",
					columns: ["reviewer_ref", "due_on", "recommendation", "completed_at"],
					rowActions: true,
				},
			],
		},
		{
			key: "review",
			table: "jrn_peer_reviews",
			label: "Review",
			singular: "Review",
			hidden: true,
			read: "ACADEMIC_READ",
			write: "ACADEMIC_WRITE",
		},
		{
			key: "jurnal",
			table: "jrn_journals",
			label: "Daftar jurnal ilmiah",
			singular: "Jurnal ilmiah",
			icon: "book",
			columns: ["name", "issn", "eissn", "doi_prefix"],
			read: "ACADEMIC_READ",
			write: "ACADEMIC_WRITE",
			children: [
				{
					table: "jrn_issues",
					fk: "journal_id",
					label: "Terbitan",
					columns: ["volume", "number", "year", "published_on"],
					create: true,
				},
			],
		},
		{
			key: "terbitan",
			table: "jrn_issues",
			label: "Terbitan",
			singular: "Terbitan",
			icon: "layers",
			columns: ["journal_id", "volume", "number", "year", "published_on"],
			read: "ACADEMIC_READ",
			write: "ACADEMIC_WRITE",
			children: [
				{
					table: "jrn_submissions",
					fk: "issue_id",
					label: "Artikel",
					columns: ["title", "author_name", "status"],
				},
			],
		},
	],
};
