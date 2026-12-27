// Row actions for the tables of the courses modules. `app/actions.ts` decides which ones show.
import type { RowAction } from "../../app/actions";

export const COURSES_ACTIONS: Record<string, RowAction[]> = {
	crs_sessions: [
		{
			table: "crs_sessions",
			key: "attendance",
			label: "Isi presensi",
			statusAction: false,
			tone: "neutral",
			statusColumn: "status",
			permission: "ACADEMIC_WRITE",
			dialog: () =>
				import("../education/screens/marks/SessionAttendance.svelte"),
			fields: [],
		},
	],
};
