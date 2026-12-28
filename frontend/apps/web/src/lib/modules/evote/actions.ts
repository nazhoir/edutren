// Row actions for the tables of the evote modules. `app/actions.ts` decides which ones show.
import { statusFieldOf } from "../../app/actionFields";
import type { RowAction } from "../../app/actions";

export const EVOTE_ACTIONS: Record<string, RowAction[]> = {
	saf_evote_elections: [
		{
			table: "saf_evote_elections",
			key: "status",
			label: "Ubah status pemilihan",
			statusAction: true,
			tone: "primary",
			statusColumn: "status",
			fields: [
				statusFieldOf("status", "Status", [
					"DRAFT",
					"OPEN",
					"CLOSED",
					"PUBLISHED",
				]),
			],
		},
		{
			table: "saf_evote_elections",
			key: "voters",
			label: "Tambah pemilih",
			statusAction: true,
			from: ["DRAFT", "OPEN"],
			tone: "neutral",
			statusColumn: "status",
			request: { method: "post", path: "/api/v1/evote/elections/{id}/voters" },
			fields: [
				{
					name: "student_id",
					label: "Peserta didik",
					kind: "person",
					ref: "mod_students",
					required: true,
				},
			],
		},
	],
};
