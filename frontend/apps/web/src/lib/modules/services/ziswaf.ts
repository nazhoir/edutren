import type { ModuleUi } from "../types";
import type { LimitOf } from "../../shared/core/types";
import { FINANCE } from "./common";

const PROGRAM_BALANCE: LimitOf = {
	by: ["program_id"],
	read: async ({ program_id }) => {
		if (!program_id) return null;
		// Loaded when it is asked for: this file is read outside the browser too.
		const { session } = await import("#lib");
		const programs = await session.client.api<
			{ program_id: string; balance_minor: number }[]
		>("/api/v1/ziswaf/report");
		const program = programs.find((row) => row.program_id === program_id);
		return program
			? { label: "Saldo program", minor: Number(program.balance_minor) }
			: null;
	},
};

export const ziswaf: ModuleUi = {
	code: "ziswaf",
	label: "ZISWAF & Donasi",
	icon: "heart",
	description:
		"Program zakat, infak, sedekah, wakaf, dan donasi beserta penerimaan, penyaluran, dan saldo tiap program.",
	views: [
		{
			key: "program",
			table: "zis_programs",
			label: "Program",
			singular: "Program",
			icon: "flag",
			columns: ["name", "fund_kind", "target_minor", "status"],
			search: ["name"],
			filters: ["fund_kind", "status"],
			...FINANCE,
			form: [
				{
					title: "Program",
					fields: ["name", "fund_kind", "target_minor", "description"],
				},
			],
			children: [
				{
					table: "zis_receipts",
					fk: "program_id",
					label: "Penerimaan",
					columns: ["donor_name", "amount_minor", "received_on", "method"],
				},
				{
					table: "zis_distributions",
					fk: "program_id",
					label: "Penyaluran",
					columns: ["recipient_name", "amount_minor", "distributed_on"],
				},
			],
		},
		{
			key: "penerimaan",
			table: "zis_receipts",
			label: "Penerimaan",
			singular: "Penerimaan",
			icon: "banknote",
			columns: [
				"program_id",
				"donor_name",
				"amount_minor",
				"received_on",
				"method",
			],
			search: ["donor_name"],
			filters: ["method"],
			...FINANCE,
			form: [
				{
					title: "Penerimaan",
					fields: [
						"program_id",
						"donor_name",
						"donor_phone",
						"amount_minor",
						"received_on",
						"method",
						"note",
					],
				},
			],
		},
		{
			key: "penyaluran",
			table: "zis_distributions",
			label: "Penyaluran",
			singular: "Penyaluran",
			icon: "send",
			columns: [
				"program_id",
				"recipient_name",
				"amount_minor",
				"distributed_on",
			],
			search: ["recipient_name"],
			...FINANCE,
			fields: { amount_minor: { limit: PROGRAM_BALANCE } },
			form: [
				{
					title: "Penyaluran",
					description: "Penyaluran tidak bisa melebihi saldo program.",
					fields: [
						"program_id",
						"recipient_name",
						"amount_minor",
						"distributed_on",
						"note",
					],
				},
			],
		},
	],
};
