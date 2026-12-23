// Roles that hold `ACADEMIC_WRITE` for grades or their own service, and only read the
// timetable. Mirror of `NOT_SCHEDULERS` in `mod-academic/src/timetable.rs`; the server
// enforces it, this copy only keeps buttons honest.
export const NOT_SCHEDULERS: ReadonlySet<string> = new Set([
	"TEACHER",
	"GURU",
	"MUSYRIF",
	"LIBRARIAN",
	"HEALTH_OFFICER",
]);

const TIMETABLE_TABLES: ReadonlySet<string> = new Set([
	"edu_schedules",
	"edu_schedule_substitutions",
	"edu_time_slots",
]);

/** This role may look at the table but not add, edit, or delete its rows. */
export function timetableReadOnly(
	roleCode: string | undefined,
	table: string | undefined,
): boolean {
	return (
		TIMETABLE_TABLES.has(table ?? "") &&
		NOT_SCHEDULERS.has((roleCode ?? "").toUpperCase())
	);
}
