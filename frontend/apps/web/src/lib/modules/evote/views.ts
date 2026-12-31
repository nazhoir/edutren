import type { ModuleUi } from "../types";

const ACADEMIC = { read: "ACADEMIC_READ", write: "ACADEMIC_WRITE" } as const;
const NOT_COURSE = ["FORMAL", "PESANTREN", "DINIYAH", "HIGHER_ED"] as const;

export const EVOTE_MODULES: ModuleUi[] = [
	{
		code: "evote",
		label: "E-Vote",
		icon: "vote",
		description:
			"Pemilihan ketua OSIS/OPPM/BEM: daftar pemilih tetap, surat suara anonim, dan hasil yang tersegel sampai pemilihan ditutup.",
		units: [...NOT_COURSE],
		views: [
			{
				key: "pemilihan",
				table: "saf_evote_elections",
				label: "Pemilihan",
				singular: "Pemilihan",
				icon: "vote",
				columns: ["title", "starts_at", "ends_at", "status"],
				filters: ["status"],
				...ACADEMIC,
				detailPanel: "evote/results",
				children: [
					{
						table: "saf_evote_candidates",
						fk: "election_id",
						label: "Calon",
						columns: ["position", "name", "description"],
						create: true,
						edit: true,
						orderBy: "position",
						locked: (election) =>
							election.status === "DRAFT"
								? null
								: "Pemilihan sudah dibuka, jadi calonnya tidak bisa diubah.",
					},
					{
						table: "saf_evote_voter_roll",
						fk: "election_id",
						label: "DPT",
						columns: ["student_id", "has_voted"],
					},
				],
			},
			{
				key: "calon",
				table: "saf_evote_candidates",
				label: "Calon",
				singular: "Calon",
				hidden: true,
				...ACADEMIC,
				form: [{ title: "Calon", fields: ["name", "description"] }],
				fields: {
					position: { label: "Nomor urut" },
					name: { hint: "Nama calon atau pasangan calon." },
					description: { label: "Visi dan misi", kind: "textarea", rows: 5 },
				},
			},
			{
				key: "dpt",
				table: "saf_evote_voter_roll",
				label: "DPT",
				singular: "Pemilih",
				hidden: true,
				readonly: true,
				read: "ACADEMIC_READ",
			},
		],
	},
];
