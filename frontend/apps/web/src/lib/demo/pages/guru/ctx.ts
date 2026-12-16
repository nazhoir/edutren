// Konteks persona guru (Ahmad Fauzi, Matematika, wali kelas X-1). Semua data dibatasi ke guru ini.
import type { Row } from "../../core/types";
import { db } from "../../data/db.svelte";

/** Mapel utama guru di penugasan aktif (Matematika, Faraidh, Statistik Pendidikan, Excel, …). */
export function subject(): string {
	const counts = new Map<string, number>();
	for (const s of mySchedules()) counts.set(String(s.subject), (counts.get(String(s.subject)) ?? 0) + 1);
	return [...counts.entries()].sort((a, b) => b[1] - a[1])[0]?.[0] ?? "Matematika";
}

export function teacher(): Row | undefined {
	return db.get("mod_employees", db.persona.teacherEmployeeId);
}

export function mySchedules(): Row[] {
	return db.where("edu_schedules", (s) => s.employee_id === db.persona.teacherEmployeeId);
}

export function myGroups(): Row[] {
	const ids = new Set(mySchedules().map((s) => String(s.study_group_id)));
	if (db.persona.homeroomGroupId) ids.add(db.persona.homeroomGroupId);
	return db.where("edu_study_groups", (g) => ids.has(g.id));
}

export function homeroom(): Row | undefined {
	return db.get("edu_study_groups", db.persona.homeroomGroupId);
}

export function myCourses(): Row[] {
	const ids = new Set(mySchedules().map((s) => String(s.study_group_id)));
	return db.where("lms_courses", (c) => ids.has(String(c.study_group_id)) && c.subject === subject());
}

export function studentsOf(groupId: string): Row[] {
	return db.where("mod_students", (s) => s.study_group_id === groupId && s.status === "ACTIVE").sort((a, b) => String(a.full_name).localeCompare(String(b.full_name)));
}

/** Siswa aktif dalam kelompok penugasan (bila 1 mapel dibagi ke >1 guru); jatuh ke seluruh siswa rombel. */
export function studentsOfSchedule(schedule: Row | undefined): Row[] {
	if (!schedule) return [];
	const groupStudents = studentsOf(String(schedule.study_group_id));
	if (!schedule.assignment_id) return groupStudents;
	const members = db.where("edu_teaching_group_members", (m) => m.assignment_id === schedule.assignment_id);
	if (!members.length) return groupStudents;
	const allowed = new Set(members.map((m) => String(m.student_id)));
	return groupStudents.filter((s) => allowed.has(s.id));
}

/** Hari ISO 1..7 dari tanggal acuan demo (Jumat 11 Des 2026 = 5). */
export const TODAY_DOW = 5;
