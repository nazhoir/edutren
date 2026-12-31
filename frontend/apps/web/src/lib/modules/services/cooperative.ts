import type { ModuleUi } from "../types";
import type { LimitOf } from "../../shared/core/types";
import { STORE } from "./common";

/** Only a withdrawal is held against what the member saved. */
const MEMBER_SAVINGS: LimitOf = {
	by: ["member_id", "saving_kind", "direction"],
	read: async ({ member_id, saving_kind, direction }) => {
		if (direction !== "OUT" || !member_id || !saving_kind) return null;
		// Loaded when it is asked for: this file is read outside the browser too.
		const { session } = await import("#lib");
		const { savings_minor } = await session.client.api<{
			savings_minor: Record<string, number>;
		}>(`/api/v1/cooperative/members/${String(member_id)}/balance`);
		return {
			label: "Saldo simpanan",
			minor: Number(savings_minor[String(saving_kind)] ?? 0),
		};
	},
};

export const cooperative: ModuleUi = {
	code: "cooperative",
	label: "Koperasi & Unit Usaha",
	icon: "store",
	description:
		"Anggota koperasi, simpanan pokok/wajib/sukarela, dan pinjaman anggota beserta angsurannya.",
	views: [
		{
			key: "anggota",
			table: "kop_members",
			label: "Anggota",
			singular: "Anggota",
			icon: "users",
			columns: ["member_no", "full_name", "joined_on", "status"],
			search: ["full_name"],
			filters: ["status"],
			...STORE,
			form: [
				{ title: "Anggota", fields: ["member_no", "person_id", "full_name", "joined_on"] },
			],
			children: [
				{
					table: "kop_savings",
					fk: "member_id",
					label: "Simpanan",
					columns: ["saving_kind", "direction", "amount_minor", "recorded_on"],
				},
				{
					table: "kop_loans",
					fk: "member_id",
					label: "Pinjaman",
					columns: ["principal_minor", "paid_minor", "tenor_months", "status"],
				},
			],
		},
		{
			key: "simpanan",
			table: "kop_savings",
			label: "Simpanan",
			singular: "Simpanan",
			icon: "piggy",
			columns: [
				"member_id",
				"saving_kind",
				"direction",
				"amount_minor",
				"recorded_on",
			],
			filters: ["saving_kind", "direction"],
			...STORE,
			fields: { amount_minor: { limit: MEMBER_SAVINGS } },
			form: [
				{
					title: "Setor atau tarik",
					description:
						"Simpanan pokok dan wajib hanya bisa ditarik setelah keanggotaan berakhir.",
					fields: [
						"member_id",
						"saving_kind",
						"direction",
						"amount_minor",
						"recorded_on",
						"note",
					],
				},
			],
		},
		{
			key: "pinjaman",
			table: "kop_loans",
			label: "Pinjaman",
			singular: "Pinjaman",
			icon: "banknote",
			columns: [
				"member_id",
				"principal_minor",
				"paid_minor",
				"tenor_months",
				"disbursed_on",
				"status",
			],
			filters: ["status"],
			...STORE,
			form: [
				{
					title: "Pinjaman",
					fields: [
						"member_id",
						"principal_minor",
						"tenor_months",
						"disbursed_on",
					],
				},
			],
		},
	],
};
