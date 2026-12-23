import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { NOT_SCHEDULERS, timetableReadOnly } from "./timetableRoles";

describe("timetableRoles", () => {
	test("daftar peran sama dengan server", () => {
		const rust = readFileSync(
			`${import.meta.dir}/../../../../../../../backend/crates/modules/mod-academic/src/timetable.rs`,
			"utf8",
		);
		const list =
			rust.match(/const NOT_SCHEDULERS[^=]*=\s*\[([^\]]*)\]/)?.[1] ?? "";
		expect([...list.matchAll(/"([A-Z_]+)"/g)].map((m) => m[1]).sort()).toEqual(
			[...NOT_SCHEDULERS].sort(),
		);
	});
	test("guru hanya melihat jadwal, tabel lain tidak terpengaruh", () => {
		expect(timetableReadOnly("TEACHER", "edu_schedules")).toBe(true);
		expect(timetableReadOnly("TEACHER", "edu_schedule_substitutions")).toBe(
			true,
		);
		expect(timetableReadOnly("TEACHER", "grd_scores")).toBe(false);
		expect(timetableReadOnly("INSTITUTION_ADMIN", "edu_schedules")).toBe(false);
		expect(timetableReadOnly(undefined, "edu_schedules")).toBe(false);
	});
});
