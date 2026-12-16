// Konteks persona siswa (Rizky Ramadhan, X-1). Semua data dibatasi milik sendiri (PORTAL_SELF).
import type { Row } from "../../core/types";
import { db } from "../../data/db.svelte";
import { walletOf } from "../../data/scope";

export { walletOf };

export function me(): Row | undefined {
	return db.get("mod_students", db.persona.studentId);
}

export function myGroupId(): string {
	return String(me()?.study_group_id ?? "");
}

/** Semua baris peserta didik orang yang sama (mis. siswa SMA + santri pondok). */
export function myRows(): Row[] {
	const person = me()?.person_id;
	return person ? db.where("mod_students", (s) => s.person_id === person) : [];
}

export function myCourses(): Row[] {
	const ids = new Set(db.where("lms_enrollments", (e) => e.student_id === db.persona.studentId).map((e) => String(e.course_id)));
	return db.where("lms_courses", (c) => ids.has(c.id) && c.status !== "DRAFT");
}

export function mySessions(): Row[] {
	return db.where("cbt_exam_sessions", (s) => s.study_group_id === myGroupId());
}

/** Dompet milik orang ini (satu dompet dipakai di semua lembaga yayasan). */
export function myWallet(): Row | undefined {
	return walletOf(db.persona.studentId);
}

export function finalScore(studentId: string, groupId: string, subject: string): number | null {
	let total = 0;
	let weight = 0;
	for (const c of db.where("grd_components", (x) => x.study_group_id === groupId && x.subject === subject)) {
		const s = db.first("grd_scores", (x) => x.component_id === c.id && x.student_id === studentId && x.status === "FINAL");
		if (s) {
			total += Number(s.score) * Number(c.weight_pct);
			weight += Number(c.weight_pct);
		}
	}
	return weight ? Math.round(total / weight) : null;
}
