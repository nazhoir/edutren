import { expect, test } from "bun:test";
import { currentSemester, inSemester, type Semester } from "./semester";

const one = (id: string, year: string, from: string, to: string, active = false): Semester => ({
	id,
	label: id,
	year,
	starts_on: from,
	ends_on: to,
	is_active: active,
});
const odd = one("odd", "2026/2027", "2026-07-13", "2026-12-20");
const even = one("even", "2026/2027", "2027-01-04", "2027-06-20", true);
const last = one("last", "2025/2026", "2026-01-05", "2026-06-20");
const all = [even, odd, last];
const shown = (table: string, row: Record<string, unknown>) =>
	all.filter((semester) => inSemester(table, { id: "1", ...row }, semester, all)).map(({ id }) => id);

test("rows show in the semester they name", () => {
	expect(shown("edu_schedules", { period_id: "odd" })).toEqual(["odd"]);
	expect(shown("saf_student_orgs", { period_id: "odd" })).toEqual(["even", "odd"]);
	expect(shown("pst_halaqahs", { period_id: "odd", status: "ACTIVE" })).toEqual(["even", "odd"]);
	expect(shown("pst_halaqahs", { period_id: "odd", status: "ENDED" })).toEqual(["odd"]);
});

test("a position still held shows in every semester since it began", () => {
	const table = "hr_position_assignments";
	expect(shown(table, { starts_on: "2026-08-01", ends_on: null })).toEqual(["even", "odd"]);
	expect(shown(table, { starts_on: "2026-08-01", ends_on: "2026-12-01" })).toEqual(["odd"]);
	expect(shown(table, { starts_on: "2020-08-01", ends_on: "2026-03-01" })).toEqual(["last"]);
});

test("dates decide where no semester is stored, and undated rows stay", () => {
	expect(shown("saf_discipline_points", { recorded_on: "2027-02-01" })).toEqual(["even"]);
	expect(shown("edu_leave_permits", {})).toEqual(["even", "odd", "last"]);
	expect(shown("mod_students", { period_id: "odd" })).toHaveLength(3);
});

// Regression: a transfer entered in the holiday was saved but shown in no semester.
test("days between semesters belong to the semester before them", () => {
	expect(shown("stu_transfers", { effective_on: "2026-12-30" })).toEqual(["odd"]);
	expect(shown("stu_transfers", { effective_on: "2027-07-01" })).toEqual(["even"]);
	expect(shown("stu_transfers", { effective_on: "2027-01-04" })).toEqual(["even"]);
});

test("a list starts at the active semester", () => {
	expect(currentSemester(all, "2026-08-01")?.id).toBe("even");
	expect(currentSemester([odd, last], "2026-08-01")?.id).toBe("odd");
	expect(currentSemester([odd, last], "2026-12-25")?.id).toBe("odd");
	expect(currentSemester([], "2026-12-25")).toBeUndefined();
});
