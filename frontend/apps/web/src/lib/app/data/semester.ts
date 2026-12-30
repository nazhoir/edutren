// Which semester a row belongs to (K-105). Rows name their semester in `period_id`, or it follows
// from their dates; lists show one semester at a time and start at the active one.
import type { Row } from "../../shared/core/types";

export interface Semester {
	id: string;
	label: string;
	year: string | null;
	starts_on: string;
	ends_on: string;
	is_active: boolean;
}

type Rule =
	/** `period_id` of the row. */
	| "semester"
	/** `period_id` of the row, but the row serves the whole academic year. */
	| "year"
	/** From the semester of the row onward, for as long as the row is active. */
	| "running"
	/** The row covers a day of the semester; without an end it goes on. */
	| { from: string; to: string }
	/** The row happened on this day. */
	| { on: string };

export const SEMESTER_RULES: Record<string, Rule> = {
	edu_study_groups: "semester",
	edu_teaching_assignments: "semester",
	edu_schedules: "semester",
	edu_schedule_substitutions: { on: "substitute_date" },
	edu_calendar_events: { from: "starts_on", to: "ends_on" },
	grd_components: "semester",
	grd_scores: "semester",
	grd_remedial_logs: { on: "created_at" },
	rpt_report_periods: "semester",
	rpt_cards: "semester",
	rpt_cocurricular: "semester",
	rpt_extracurricular_grades: "semester",
	cur_teaching_modules: "semester",
	lms_courses: "semester",
	lms_submissions: { on: "submitted_at" },
	cbt_exams: { from: "starts_at", to: "ends_at" },
	stu_transfers: { on: "effective_on" },
	hr_transfers: { on: "effective_on" },
	hr_position_assignments: { from: "starts_on", to: "ends_on" },
	mod_attendance: { on: "attendance_date" },
	saf_discipline_points: { on: "recorded_on" },
	saf_warning_letters: { on: "issued_on" },
	saf_student_orgs: "year",
	bk_programs: "year",
	bk_classical_services: { on: "held_on" },
	bk_sessions: { on: "scheduled_at" },
	bk_home_visits: { on: "visited_on" },
	bk_interest_assessments: { on: "assessed_on" },
	bk_parent_summons: { on: "issued_on" },
	bk_referrals: { on: "referred_on" },
	bk_anecdotal_notes: { on: "observed_on" },
	bk_behavior_contracts: { on: "agreed_on" },
	pst_halaqahs: "running",
	pst_kitab_progress: { on: "recorded_on" },
	pst_prayer_attendance: { on: "prayer_date" },
	pst_room_inspections: { on: "inspected_on" },
	pst_tahfidz_exams: { on: "examined_on" },
	pst_visits: { on: "visit_date" },
	edu_tahfidz_logs: { on: "recorded_on" },
	edu_dorm_placements: { from: "starts_on", to: "ends_on" },
	edu_leave_permits: { from: "starts_at", to: "ends_at" },
	edu_health_visits: { on: "visited_at" },
	ind_pkl_placements: { from: "starts_on", to: "ends_on" },
	pt_class_offerings: "semester",
	pt_krs_entries: "semester",
	pt_student_semesters: "semester",
	pt_academic_leaves: "semester",
	pt_bap_logs: { on: "held_on" },
};

const day = (value: unknown): string | null =>
	typeof value === "string" && value.length >= 10 ? value.slice(0, 10) : null;

/** Rows that name no semester and no date stay visible, so nothing disappears silently. */
export function inSemester(
	table: string,
	row: Row,
	semester: Semester,
	all: readonly Semester[],
): boolean {
	const rule = SEMESTER_RULES[table];
	if (!rule) return true;
	if (typeof rule === "string") {
		if (!row.period_id || row.period_id === semester.id) return true;
		const own = all.find(({ id }) => id === row.period_id);
		if (rule === "semester" || !own) return false;
		if (rule === "year") return own.year !== null && own.year === semester.year;
		return (
			(row.status == null || row.status === "ACTIVE") &&
			own.starts_on <= semester.starts_on
		);
	}
	const from = day(row["on" in rule ? rule.on : rule.from]);
	if (!from) return true;
	const to = "on" in rule ? from : day(row[rule.to]);
	// The holiday between two semesters belongs to the one before it, as in `edutren_period_at`.
	const next = all
		.map(({ starts_on }) => starts_on)
		.filter((start) => start > semester.starts_on)
		.sort()[0];
	return (!next || from < next) && (!to || to >= semester.starts_on);
}

/** The active semester, else the one that holds today, else the newest that has begun. */
export function currentSemester(
	all: readonly Semester[],
	today: string,
): Semester | undefined {
	return (
		all.find((one) => one.is_active) ??
		all.find((one) => one.starts_on <= today && one.ends_on >= today) ??
		all.find((one) => one.starts_on <= today)
	);
}

/** Two years can both have a "Ganjil", so the year is said when the name does not hold it. */
export const semesterLabel = ({ label, year }: Semester): string =>
	year && !label.includes(year) ? `${label} · ${year}` : label;
