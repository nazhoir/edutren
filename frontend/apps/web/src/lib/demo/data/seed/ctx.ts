// Konteks bersama generator data contoh per lembaga. Fungsi `add` mengisi `scope_id` dari lingkup aktif
// (`inScope`), sehingga setiap generator cukup membungkus isinya dengan lembaga pemiliknya.
import type { Rng } from "../../core/rng";
import type { Row } from "../../core/types";

export interface SmaRefs {
	teacher: Row;
	principal: Row;
	counselors: Row[];
	employees: Row[];
	employeeUser: Record<string, Row>;
	staffUsers: Record<string, Row>;
	students: Row[];
	activeStudents: Row[];
	studentsByGroup: Record<string, Row[]>;
	groups: Row[];
	homeroomGroup: Row;
	me: Row;
	sibling: Row;
	guardianPerson: Row;
	mother: Row;
	guardianUser: Row;
	studentUser: Record<string, Row>;
	activePeriod: Row;
	periods: Row[];
	levels: Row[];
	curricula: Row[];
	schedules: Row[];
	teacherBySubject: Record<string, Row>;
	extraTeachers: Row[];
	templates: Row[];
	approval: (code: string, module: string, entityId: string, status: string, requesterId: string, stage?: number) => Row;
}

export interface SeedCtx {
	rng: Rng;
	add: (name: string, values: Record<string, unknown>) => Row;
	rows: (name: string) => Row[];
	at: (days: number, h?: number, m?: number) => string;
	on: (days: number) => string;
	past: (maxDays: number, minDays?: number) => string;
	person: (name: string, gender: "L" | "P", birth: Date, extra?: Record<string, unknown>) => Row;
	user: (display: string, email: string, role: string, personId: string | null, status?: string, extra?: Record<string, unknown>) => Row;
	/** Jalankan `fn` dengan `scope_id` bawaan = `scope`. */
	inScope: <T>(scope: string, fn: () => T) => T;
	scope: () => string;
	sma: SmaRefs;
}

/** Hasil generator unit yang dipakai persona & generator lain. */
export interface UnitSeed {
	unitId: string;
	period: Row;
	employees: Row[];
	students: Row[];
	groups: Row[];
	/** Baris pegawai Ahmad Fauzi di lembaga ini (bila bertugas). */
	teacherRow?: Row;
	/** Baris peserta didik persona di lembaga ini. */
	personaStudent?: Row;
	extra?: Record<string, Row | Row[] | undefined>;
}
