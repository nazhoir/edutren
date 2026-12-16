// Pembantu generator lintas lembaga: pegawai/peserta didik yang dapat memakai orang (NIK) dan akun yang
// sama di beberapa lembaga — inti dari direktori orang tingkat yayasan.
import { isoDate } from "../../core/format";
import type { Row } from "../../core/types";
import * as F from "../faker";
import type { SeedCtx } from "./ctx";

export interface EmployeeSpec {
	name: string;
	gender: "L" | "P";
	position: string;
	status?: string;
	/** Orang yang sudah ada (pegawai yang bertugas di beberapa lembaga). */
	person?: Row;
	/** Akun yang sudah ada; bila kosong dibuat akun baru. */
	user?: Row | null;
	role?: string;
	domain?: string;
	extra?: Record<string, unknown>;
}

export function roleForPosition(position: string): string {
	if (/BK|Konselor/.test(position)) return "COUNSELOR";
	if (/Kepala Sekolah|Mudir|Ketua STAI|Direktur|Pengasuh/.test(position)) return "PRINCIPAL";
	if (/Guru|Wakasek|Dosen|Ustadz|Ustadzah|Instruktur|Muhaffizh|Wali kelas/.test(position)) return "TEACHER";
	return "STAFF";
}

export function makeEmployee(ctx: SeedCtx, spec: EmployeeSpec): { employee: Row; user: Row | null; person: Row } {
	const { rng, add, person, user, past } = ctx;
	const birth = spec.person ? new Date(`${String(spec.person.birth_date)}T00:00:00Z`) : F.birthDate(rng, 26, 58);
	const p = spec.person ?? person(spec.name, spec.gender, birth);
	const status = spec.status ?? "ACTIVE";
	const married = rng.chance(0.7);
	const employee = add("mod_employees", {
		nik: p.nik,
		full_name: spec.name,
		birth_date: p.birth_date,
		birth_place: p.birth_place,
		gender: spec.gender,
		education: rng.pick(["S1 Pendidikan", "S1 Pendidikan", "S2 Pendidikan", "S1", "D3"]),
		position: spec.position,
		status,
		marital_status: married ? "KAWIN" : "BELUM KAWIN",
		spouse_name: married ? F.personName(rng, spec.gender === "L" ? "P" : "L").name : null,
		person_id: p.id,
		sk_issued_at: status === "ACTIVE" ? past(900, 60) : null,
		nip: null,
		nuptk: rng.digits(16),
		employment_type: rng.pick(["GTY", "GTY", "GTT", "HONORER"]),
		phone: p.phone,
		email: F.emailFor(spec.name, spec.domain ?? "alhikmah.sch.id"),
		...spec.extra,
	});
	let account: Row | null = spec.user ?? null;
	if (spec.user === undefined) {
		const uStatus = status === "ACTIVE" ? "ACTIVE" : status === "PENDING_SK" ? "INVITED" : "DISABLED";
		account = user(spec.name, String(employee.email), spec.role ?? roleForPosition(spec.position), p.id, uStatus);
	}
	return { employee, user: account, person: p };
}

export interface StudentSpec {
	name: string;
	gender: "L" | "P";
	minAge: number;
	maxAge: number;
	group?: Row | null;
	grade: string;
	status?: string;
	nis: string;
	enrolledOn: string;
	person?: Row;
	user?: Row | null;
	domain: string;
	extra?: Record<string, unknown>;
}

export function makeStudent(ctx: SeedCtx, spec: StudentSpec): { student: Row; user: Row | null; person: Row } {
	const { rng, add, person, user } = ctx;
	const p = spec.person ?? person(spec.name, spec.gender, F.birthDate(rng, spec.minAge, spec.maxAge));
	const status = spec.status ?? "ACTIVE";
	const student = add("mod_students", {
		nik: p.nik,
		full_name: spec.name,
		birth_date: p.birth_date,
		grade: spec.group ? String(spec.group.name) : spec.grade,
		status,
		person_id: p.id,
		nisn: spec.grade.match(/^(VII|VIII|IX|X|XI|XII)/) ? `00${rng.digits(8)}` : null,
		nis: spec.nis,
		gender: spec.gender,
		birth_place: p.birth_place,
		religion: "ISLAM",
		address: p.address,
		study_group_id: spec.group?.id ?? null,
		enrolled_on: spec.enrolledOn,
		...spec.extra,
	});
	let account: Row | null = spec.user ?? null;
	if (spec.user === undefined) account = user(spec.name, `${spec.nis.replace(/[^0-9A-Za-z]/g, "").toLowerCase()}@${spec.domain}`, "STUDENT", p.id, status === "ACTIVE" ? "ACTIVE" : "DISABLED");
	return { student, user: account, person: p };
}

/** Wali baru untuk peserta didik (atau wali yang sudah ada bila diberikan). */
export function linkGuardian(ctx: SeedCtx, student: Row, guardian?: Row, relation = "AYAH"): Row {
	const g = guardian ?? ctx.person(F.personName(ctx.rng, relation === "IBU" ? "P" : "L").name, relation === "IBU" ? "P" : "L", F.birthDate(ctx.rng, 38, 56));
	ctx.add("core_guardianships", { guardian_person_id: g.id, student_id: student.id, relation });
	return g;
}

/** Hari sekolah (Senin–Jumat) ke belakang dari tanggal acuan. */
export function schoolDays(count: number, includeSaturday = false): number[] {
	const out: number[] = [];
	const today = new Date(Date.UTC(2026, 11, 11));
	for (let offset = 0; out.length < count; offset--) {
		const d = new Date(today.getTime() + offset * 86_400_000).getUTCDay();
		if (d !== 0 && (includeSaturday || d !== 6)) out.push(offset);
	}
	return out;
}

export function birthYears(rng: SeedCtx["rng"], minAge: number, maxAge: number): string {
	return isoDate(F.birthDate(rng, minAge, maxAge));
}

/** Predikat diniyah/tahfidz pesantren dari nilai 0–100. */
export function pesantrenPredicate(score: number): string {
	if (score >= 90) return "MUMTAZ";
	if (score >= 80) return "JAYYID_JIDDAN";
	if (score >= 70) return "JAYYID";
	if (score >= 60) return "MAQBUL";
	return "RASIB";
}

/** Huruf mutu & bobot perguruan tinggi (peraturan akademik STAI, mengacu SN-Dikti). */
export const PT_SCALE: [number, string, number][] = [
	[85, "A", 4],
	[80, "A-", 3.75],
	[75, "B+", 3.5],
	[70, "B", 3],
	[65, "B-", 2.75],
	[60, "C+", 2.5],
	[55, "C", 2],
	[40, "D", 1],
	[0, "E", 0],
];

export function ptLetter(score: number): { letter: string; point: number } {
	for (const [min, letter, point] of PT_SCALE) if (score >= min) return { letter, point };
	return { letter: "E", point: 0 };
}
