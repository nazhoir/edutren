// Roles that hold `ACADEMIC_WRITE` for grades or their own service, and only read what the
// academic office keeps. Mirror of `NOT_THE_OFFICE` in `edutren-core/src/permissions.rs`; the
// server enforces it, this copy only keeps buttons honest.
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
	"pt_class_offerings",
	"pt_prior_courses",
	"pt_study_programs",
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
