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
						table: "saf_evote_voter_roll",
						fk: "election_id",
						label: "DPT",
						columns: ["student_id", "has_voted"],
					},
				],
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
