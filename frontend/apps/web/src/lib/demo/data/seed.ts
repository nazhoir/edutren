// Data contoh demo yang saling berelasi. Deterministik (PRNG berbenih) dan berpatokan pada
// DEMO_TODAY agar hasil SSR sama dengan peramban. Semua nama, NIK, dan angka fiktif.
import { addDays, DEMO_TODAY, isoDate } from "../core/format";
import { Rng } from "../core/rng";
import type { Row } from "../core/types";
import * as F from "./faker";
import { SCHEMA } from "./schema";
import type { SeedCtx } from "./seed/ctx";
import { seedCrossUnit } from "./seed/crossUnit";
import { seedDiniyah } from "./seed/diniyah";
import { seedFoundation } from "./seed/foundation";
import { seedLkp } from "./seed/lkp";
import { seedPondok } from "./seed/pondok";
import { seedSmp } from "./seed/smp";
import { seedStai } from "./seed/stai";
import { FOUNDATION, UNITS } from "./units";

export type Tables = Record<string, Row[]>;

export interface PersonaIds {
	adminUserId: string;
	foundationAdminUserId: string;
	teacherEmployeeId: string;
	teacherUserId: string;
	teacherPersonId: string;
	homeroomGroupId: string;
	studentId: string;
	studentUserId: string;
	studentPersonId: string;
	siblingStudentId: string;
	guardianPersonId: string;
	guardianUserId: string;
	activePeriodId: string;
	unitId: string;
	/** Baris pegawai Ahmad Fauzi per lembaga (satu orang, banyak penugasan). */
	teacherEmployeeIds: Record<string, string>;
	/** Baris peserta didik persona portal: `<persona>:<unit>`. */
	studentIds: Record<string, string>;
	studentUserIds: Record<string, string>;
	/** Periode aktif per lembaga. */
	periodIds: Record<string, string>;
	/** Rombel/kelas wali Ahmad per lembaga (bila ada). */
	homeroomGroupIds: Record<string, string>;
}

export interface Seeded {
	tables: Tables;
	persona: PersonaIds;
}

const SLOTS: [number, number][] = [
	[420, 510],
	[510, 600],
	[615, 705],
	[750, 840],
];

export function seed(): Seeded {
	const rng = new Rng("postren-demo-2026");
	const tables: Tables = {};
	for (const name of Object.keys(SCHEMA)) tables[name] = [];

	const at = (days: number, h = 8, m = 0): string => new Date(Date.UTC(2026, 11, 11 + days, h - 7, m)).toISOString();
	const on = (days: number): string => isoDate(addDays(DEMO_TODAY, days));
	const past = (maxDays: number, minDays = 1): string => at(-rng.int(minDays, maxDays), rng.int(7, 16), rng.pick([0, 10, 15, 25, 30, 45]));

	function parseDefault(def: string | undefined, created: string): unknown {
		if (def === undefined) return null;
		const text = def.replace(/::\w+(\[\])?$/, "").trim();
		if (/^now\(\)$/i.test(text) || /^current_timestamp$/i.test(text)) return created;
		if (/^current_date$/i.test(text)) return created.slice(0, 10);
		if (/^true$/i.test(text)) return true;
		if (/^false$/i.test(text)) return false;
		if (/^-?\d+(\.\d+)?$/.test(text)) return Number(text);
		if (/^gen_random_uuid\(\)$/i.test(text)) return rng.uuid();
		const quoted = /^'(.*)'$/s.exec(text);
		if (quoted) {
			const inner = quoted[1] ?? "";
			if (inner === "{}") return {};
			if (inner === "[]") return [];
			if (inner.startsWith("{") || inner.startsWith("[")) {
				try {
					return JSON.parse(inner);
				} catch {
					return inner;
				}
			}
			return inner;
		}
		return null;
	}

	let scopeId = "unit-sma";
	function inScope<T>(scope: string, fn: () => T): T {
		const previous = scopeId;
		scopeId = scope;
		try {
			return fn();
		} finally {
			scopeId = previous;
		}
	}

	function add(name: string, values: Record<string, unknown>): Row {
		const def = SCHEMA[name];
		if (!def) throw new Error(`seed: tabel ${name} tidak ada`);
		const created = (values.created_at as string | undefined) ?? past(160, 20);
		const row: Row = { id: (values.id as string | undefined) ?? rng.uuid() };
		for (const col of def.columns) {
			if (col.name === "id") continue;
			if (col.name in values) row[col.name] = values[col.name];
			else if (col.name === "created_at") row[col.name] = created;
			else if (col.name === "updated_at") row[col.name] = created;
			else if (col.name === "scope_type") row[col.name] = scopeId === FOUNDATION.id ? "FOUNDATION" : "INSTITUTION";
			else if (col.name === "scope_id") row[col.name] = scopeId;
			else row[col.name] = parseDefault(col.default, created);
		}
		(tables[name] as Row[]).push(row);
		return row;
	}

	const rows = (name: string): Row[] => tables[name] as Row[];

	// ---------------------------------------------------------------- inti
	for (const u of UNITS) {
		add("core_units", { id: u.id, name: u.name, category: u.category, level_label: u.level, npsn: u.npsn ?? null, nsm: u.nsm ?? null, nspp: u.nspp ?? null, nsmd: u.nsmd ?? null, diniyah_type: u.diniyahType ?? null, parent_unit_id: u.parentId ?? null, calendar: u.calendar, governance_mode: u.governance, address: u.address, status: "ACTIVE", code: u.code, short_name: u.short });
	}

	function person(name: string, gender: "L" | "P", birth: Date, extra: Record<string, unknown> = {}): Row {
		return add("core_persons", {
			nik: F.nik(rng, birth, gender),
			full_name: name,
			birth_date: isoDate(birth),
			birth_place: rng.pick(F.CITIES),
			gender,
			phone: F.phone(rng),
			email: F.emailFor(name, rng.pick(["gmail.com", "yahoo.co.id", "contoh.id"])),
			address: `${rng.pick(F.STREETS)} No. ${rng.int(1, 120)}, ${rng.pick(F.CITIES)}`,
			...extra,
		});
	}

	function user(display: string, email: string, role: string, personId: string | null, status = "ACTIVE", extra: Record<string, unknown> = {}): Row {
		return add("core_users", {
			display_name: display,
			email,
			person_id: personId,
			role_code: role,
			status,
			is_superadmin: false,
			last_login_at: status === "ACTIVE" ? past(10, 0) : null,
			...extra,
		});
	}

	// Akun staf administrasi untuk tiap peran.
	const adminStaff: [string, "L" | "P", string, string][] = [
		["Siti Rahmawati, S.Pd.", "P", "INSTITUTION_ADMIN", "admin"],
		["H. Abdul Malik, M.M.", "L", "FOUNDATION_ADMIN", "yayasan"],
		["Rina Kartika, S.E.", "P", "FINANCE", "keuangan"],
		["Dewi Anggraini, S.E.", "P", "TREASURER", "bendahara"],
		["Yuni Safitri", "P", "CASHIER", "kasir"],
		["Bagus Setiawan, S.Psi.", "L", "HR", "sdm"],
		["Laila Hasanah, S.I.Kom.", "P", "HUMAS", "humas"],
		["Nur Hidayah, S.A.P.", "P", "STAFF", "tu"],
	];
	const staffUsers: Record<string, Row> = {};
	for (const [name, gender, role, mail] of adminStaff) {
		const p = person(name, gender, F.birthDate(rng, 28, 55));
		staffUsers[role] = user(name, `${mail}@alhikmah.sch.id`, role, p.id, "ACTIVE", { is_superadmin: role === "INSTITUTION_ADMIN" });
	}
	user("Operator Baru", "operator.baru@alhikmah.sch.id", "STAFF", null, "INVITED", { last_login_at: null });
	user("Akun Terkunci", "terkunci@alhikmah.sch.id", "STAFF", null, "LOCKED");
	user("Mantan Staf", "mantan.staf@alhikmah.sch.id", "STAFF", null, "DISABLED");

	// ---------------------------------------------------------------- akademik dasar
	const periods = [
		add("edu_academic_periods", { name: "2025/2026 Ganjil", starts_on: "2025-07-14", ends_on: "2025-12-20", is_active: false }),
		add("edu_academic_periods", { name: "2025/2026 Genap", starts_on: "2026-01-05", ends_on: "2026-06-20", is_active: false }),
		add("edu_academic_periods", { name: "2026/2027 Ganjil", starts_on: "2026-07-13", ends_on: "2026-12-19", is_active: true }),
	];
	const activePeriod = periods[2] as Row;
	const levels = ["X", "XI", "XII"].map((name, i) => add("edu_grade_levels", { name, sequence: 10 + i }));
	const specs = [
		add("edu_specializations", { code: "MIPA", name: "Matematika dan Ilmu Pengetahuan Alam" }),
		add("edu_specializations", { code: "IPS", name: "Ilmu Pengetahuan Sosial" }),
		add("edu_specializations", { code: "BHS", name: "Bahasa dan Budaya" }),
	];
	const curricula = [
		add("cur_curricula", { framework_type: "MERDEKA", name: "Kurikulum Merdeka SMA (Permendikdasmen 13/2025)", grading_scale_config: { min: 0, max: 100, kktp: 75, bobot: { sumatif_lm: 60, sas: 40 }, interval_kktp: [[0, 60, "Belum mencapai — remedial seluruh bagian"], [61, 70, "Belum mencapai — remedial bagian yang diperlukan"], [71, 80, "Sudah mencapai — tidak perlu remedial"], [81, 100, "Di atas ketuntasan — pengayaan/tantangan"]] } }),
		add("cur_curricula", { framework_type: "K13", name: "Kurikulum 2013 (arsip — kelas XII 2025/2026)", grading_scale_config: { min: 0, max: 100, kkm: 75 } }),
		add("cur_curricula", { framework_type: "PESANTREN_KMI", name: "Kurikulum KMI Pondok", grading_scale_config: { skala: "1-10" } }),
		add("cur_curricula", { framework_type: "OBE_HIGHER_ED", name: "Kurikulum OBE STAI", grading_scale_config: { skala: "A-E", ipk: true } }),
	];

	// ---------------------------------------------------------------- pegawai
	const TIMETABLE_SUBJECTS = F.SUBJECTS_FORMAL.slice(0, 10);
	const employees: Row[] = [];
	const teacherBySubject: Record<string, Row> = {};
	const employeeUser: Record<string, Row> = {};

	function employee(name: string, gender: "L" | "P", position: string, status: string, extra: Record<string, unknown> = {}): Row {
		const birth = F.birthDate(rng, 26, 59);
		const p = person(name, gender, birth);
		const married = rng.chance(0.7);
		const row = add("mod_employees", {
			nik: p.nik,
			full_name: name,
			birth_date: p.birth_date,
			birth_place: p.birth_place,
			gender,
			education: rng.pick(["S1 Pendidikan", "S1 Pendidikan", "S2 Pendidikan", "S1", "D3"]),
			position,
			status,
			marital_status: married ? "KAWIN" : "BELUM KAWIN",
			spouse_name: married ? F.personName(rng, gender === "L" ? "P" : "L").name : null,
			person_id: p.id,
			sk_issued_at: status === "ACTIVE" ? past(900, 60) : null,
			nip: rng.chance(0.3) ? `19${rng.int(70, 99)}${rng.digits(14)}` : null,
			nuptk: rng.digits(16),
			employment_type: rng.pick(["GTY", "GTY", "GTT", "PNS", "PPPK", "HONORER"]),
			phone: p.phone,
			email: F.emailFor(name, "alhikmah.sch.id"),
			...extra,
		});
		employees.push(row);
		const role = /BK/.test(position) ? "COUNSELOR" : /Kepala Sekolah/.test(position) ? "PRINCIPAL" : /Guru|Wakasek|Dosen/.test(position) ? "TEACHER" : "STAFF";
		const uStatus = status === "ACTIVE" ? "ACTIVE" : status === "PENDING_SK" ? "INVITED" : "DISABLED";
		employeeUser[row.id] = user(name, String(row.email), role, p.id, uStatus);
		return row;
	}

	// Persona guru: Ahmad Fauzi (Matematika, wali kelas X-1).
	const teacher = employee("Ahmad Fauzi, S.Pd.", "L", "Guru Matematika", "ACTIVE", { birth_date: "1988-04-17", marital_status: "KAWIN" });
	teacherBySubject.Matematika = teacher;
	for (const subject of TIMETABLE_SUBJECTS.slice(1)) {
		const p = F.staffName(rng);
		teacherBySubject[subject] = employee(p.name, p.gender, `Guru ${subject}`, "ACTIVE");
	}
	const extraTeachers = ["PPKn", "Pendidikan Agama Islam", "PJOK", "Seni Budaya", "Informatika"].map((subject) => {
		const p = F.staffName(rng);
		return employee(p.name, p.gender, `Guru ${subject}`, "ACTIVE");
	});
	const principal = employee("Drs. Bambang Hermawan, M.Pd.", "L", "Kepala Sekolah", "ACTIVE");
	const counselors = [employee("Nur Aulia, S.Psi.", "P", "Guru BK", "ACTIVE"), employee("Faris Halim, S.Pd.", "L", "Guru BK", "ACTIVE")];
	const staffRoles: [string, string][] = [
		["Wakasek Kurikulum", "ACTIVE"],
		["Wakasek Kesiswaan", "ACTIVE"],
		["Kepala Tata Usaha", "ACTIVE"],
		["Staf Tata Usaha", "ACTIVE"],
		["Staf Tata Usaha", "PENDING_SK"],
		["Pustakawan", "ACTIVE"],
		["Laboran", "ACTIVE"],
		["Operator Dapodik", "ACTIVE"],
		["Musyrif Asrama", "ACTIVE"],
		["Musyrifah Asrama", "ACTIVE"],
		["Guru Bahasa Arab", "PENDING_SK"],
		["Guru Tahfidz", "REJECTED_SK"],
		["Satpam", "ACTIVE"],
		["Petugas Kebersihan", "INACTIVE"],
		["Guru Sejarah (purna tugas)", "RETIRED"],
		["Guru Honorer TIK", "TERMINATED"],
	];
	for (const [position, status] of staffRoles) {
		const p = F.staffName(rng, /Musyrifah/.test(position) ? "P" : undefined);
		employee(p.name, p.gender, position, status);
	}
	for (const emp of employees) {
		const levelsEdu = rng.chance(0.4) ? ["S1", "S2"] : ["S1"];
		for (const level of levelsEdu) {
			const yearOut = level === "S1" ? rng.int(2003, 2015) : rng.int(2016, 2023);
			add("mod_employee_educations", { employee_id: emp.id, level, year_in: yearOut - (level === "S1" ? 4 : 2), year_out: yearOut, diploma_number: `${rng.digits(4)}/UN${rng.int(10, 60)}/${yearOut}`, diploma_key: `ijazah/${String(emp.full_name).split(",")[0]?.toLowerCase().replace(/\s+/g, "-")}-${level.toLowerCase()}.pdf` });
		}
	}

	// ---------------------------------------------------------------- rombel & siswa
	const groupSpecs: [string, number, number | null][] = [
		["X-1", 0, null],
		["X-2", 0, null],
		["XI IPA 1", 1, 0],
		["XI IPS 1", 1, 1],
		["XII IPA 1", 2, 0],
		["XII IPS 1", 2, 1],
	];
	const homeroomPool = rng.shuffle(employees.filter((e) => /^Guru (?!BK)/.test(String(e.position)) && e.id !== teacher.id && e.status === "ACTIVE"));
	const groups = groupSpecs.map(([name, levelIdx, specIdx], i) =>
		add("edu_study_groups", {
			period_id: activePeriod.id,
			grade_level_id: (levels[levelIdx] as Row).id,
			name,
			group_type: "PRIMARY_HOMEROOM",
			specialization_id: specIdx === null ? null : (specs[specIdx] as Row).id,
			homeroom_employee_id: i === 0 ? teacher.id : (homeroomPool[i] as Row).id,
			quota: 36,
			curriculum_id: (curricula[0] as Row).id,
		}),
	);
	const electives = [
		add("edu_study_groups", { period_id: activePeriod.id, grade_level_id: (levels[1] as Row).id, name: "Peminatan Informatika", group_type: "ELECTIVE_MOVING_CLASS", specialization_id: null, homeroom_employee_id: null, quota: 24, curriculum_id: (curricula[0] as Row).id }),
		add("edu_study_groups", { period_id: activePeriod.id, grade_level_id: (levels[2] as Row).id, name: "Peminatan Bahasa Jepang", group_type: "ELECTIVE_MOVING_CLASS", specialization_id: (specs[2] as Row).id, homeroom_employee_id: null, quota: 24, curriculum_id: (curricula[0] as Row).id }),
	];
	const homeroomGroup = groups[0] as Row;

	const students: Row[] = [];
	const studentsByGroup: Record<string, Row[]> = {};
	const studentUser: Record<string, Row> = {};
	const guardianOf: Record<string, Row> = {};

	function student(name: string, gender: "L" | "P", group: Row | null, status: string, grade: string, extra: Record<string, unknown> = {}): Row {
		const birth = F.birthDate(rng, grade === "X" ? 15 : grade === "XI" ? 16 : 17, grade === "X" ? 16 : grade === "XI" ? 17 : 18);
		const p = person(name, gender, birth);
		const row = add("mod_students", {
			nik: p.nik,
			full_name: name,
			birth_date: p.birth_date,
			grade: group ? String(group.name) : grade,
			status,
			person_id: p.id,
			nisn: `00${rng.digits(8)}`,
			nis: `${2024 + ["XII", "XI", "X"].indexOf(grade)}${rng.digits(4)}`,
			gender,
			birth_place: p.birth_place,
			religion: rng.weighted([["ISLAM", 95], ["KRISTEN", 3], ["KATOLIK", 2]] as const),
			address: p.address,
			study_group_id: group?.id ?? null,
			enrolled_on: `${2024 + ["XII", "XI", "X"].indexOf(grade)}-07-15`,
			...extra,
		});
		students.push(row);
		if (group) {
			const list = studentsByGroup[group.id] ?? [];
			list.push(row);
			studentsByGroup[group.id] = list;
		}
		studentUser[row.id] = user(name, `${String(row.nis)}@siswa.alhikmah.sch.id`, "STUDENT", p.id, status === "ACTIVE" ? "ACTIVE" : "DISABLED");
		return row;
	}

	// Persona siswa dan saudaranya (wali yang sama).
	const me = student("Rizky Ramadhan", "L", homeroomGroup, "ACTIVE", "X", { birth_date: "2010-03-21" });
	const sibling = student("Nadia Putri Wijaya", "P", groups[2] as Row, "ACTIVE", "XI");
	const statusPlan: Record<number, string> = { 7: "ON_LEAVE", 33: "ON_LEAVE", 58: "TRANSFERRED_OUT", 71: "DROPPED_OUT", 89: "ON_LEAVE", 102: "TRANSFERRED_OUT", 111: "DROPPED_OUT" };
	let counter = 0;
	groups.forEach((group, gi) => {
		const grade = gi < 2 ? "X" : gi < 4 ? "XI" : "XII";
		const target = 20 - (studentsByGroup[group.id]?.length ?? 0);
		for (let i = 0; i < target; i++) {
			counter++;
			const p = F.personName(rng);
			student(p.name, p.gender, group, statusPlan[counter] ?? "ACTIVE", grade);
		}
	});
	for (let i = 0; i < 10; i++) {
		const p = F.personName(rng);
		student(p.name, p.gender, null, "GRADUATED", "XII", { enrolled_on: "2023-07-17" });
	}
	const activeStudents = students.filter((s) => s.status === "ACTIVE");

	for (const s of students) {
		if (!s.study_group_id) continue;
		add("edu_study_group_memberships", { study_group_id: s.study_group_id, student_id: s.id, primary_period_id: activePeriod.id, joined_on: "2026-07-13" });
	}
	for (const [i, group] of electives.entries()) {
		const pool = activeStudents.filter((s) => String(s.grade).startsWith(i === 0 ? "XI" : "XII"));
		for (const s of rng.sample(pool, 14)) add("edu_study_group_memberships", { study_group_id: group.id, student_id: s.id, primary_period_id: null, joined_on: "2026-07-20" });
	}

	// Wali: persona Hendra Wijaya untuk Rizky dan Nadia; wali lain untuk siswa lain.
	const guardianPerson = person("Hendra Wijaya", "L", new Date(Date.UTC(1979, 6, 2)));
	const guardianUser = user("Hendra Wijaya", "hendra.wijaya@gmail.com", "GUARDIAN", guardianPerson.id);
	const mother = person("Sri Lestari", "P", new Date(Date.UTC(1982, 2, 9)));
	for (const s of [me, sibling]) {
		add("core_guardianships", { guardian_person_id: guardianPerson.id, student_id: s.id, relation: "AYAH" });
		add("core_guardianships", { guardian_person_id: mother.id, student_id: s.id, relation: "IBU" });
		guardianOf[s.id] = guardianPerson;
	}
	for (const s of students) {
		if (guardianOf[s.id]) continue;
		const g = person(F.personName(rng, "L").name, "L", F.birthDate(rng, 38, 55));
		add("core_guardianships", { guardian_person_id: g.id, student_id: s.id, relation: rng.pick(["AYAH", "AYAH", "IBU", "WALI"]) });
		guardianOf[s.id] = g;
		if (rng.chance(0.25)) user(String(g.full_name), String(g.email), "GUARDIAN", g.id, rng.chance(0.8) ? "ACTIVE" : "INVITED");
	}

	// ---------------------------------------------------------------- jadwal
	const schedules: Row[] = [];
	groups.forEach((group, g) => {
		for (let slot = 0; slot < 20; slot++) {
			const subject = TIMETABLE_SUBJECTS[(slot + g * 3) % 10] as string;
			const [start, end] = SLOTS[slot % 4] as [number, number];
			schedules.push(
				add("edu_schedules", {
					period_id: activePeriod.id,
					study_group_id: group.id,
					subject,
					employee_id: (teacherBySubject[subject] as Row).id,
					day_of_week: Math.floor(slot / 4) + 1,
					starts_minute: start,
					ends_minute: end,
					room: F.ROOMS[g % F.ROOMS.length],
				}),
			);
		}
	});
	electives.forEach((group, i) => {
		const t = extraTeachers[i === 0 ? 4 : 3] as Row;
		schedules.push(add("edu_schedules", { period_id: activePeriod.id, study_group_id: group.id, subject: i === 0 ? "Informatika Lanjut" : "Bahasa Jepang", employee_id: t.id, day_of_week: 3, starts_minute: 870, ends_minute: 960, room: "Lab Komputer" }));
	});
	const mySchedules = schedules.filter((s) => s.employee_id === teacher.id);
	for (const [i, s] of mySchedules.slice(0, 3).entries()) {
		add("edu_schedule_substitutions", { schedule_id: s.id, substitute_employee_id: (extraTeachers[i] as Row).id, substitute_date: on(i * 7 - 7), reason: ["Diklat guru penggerak", "Sakit", "Mendampingi lomba"][i] });
	}
	for (const s of rng.sample(schedules.filter((x) => x.employee_id !== teacher.id), 4)) {
		add("edu_schedule_substitutions", { schedule_id: s.id, substitute_employee_id: teacher.id, substitute_date: on(rng.int(-20, 5)), reason: rng.pick(["Cuti melahirkan", "Tugas dinas", "Sakit"]) });
	}

	// ---------------------------------------------------------------- penilaian & rapor
	const COMPONENTS: [string, number][] = [
		["Sumatif Lingkup Materi 1", 30],
		["Sumatif Lingkup Materi 2", 30],
		["Sumatif Akhir Semester", 40],
	];
	groups.forEach((group, g) => {
		for (const subject of TIMETABLE_SUBJECTS) {
			for (const [ci, [name, weight]] of COMPONENTS.entries()) {
				const comp = add("grd_components", { study_group_id: group.id, subject, name, weight_pct: weight, kktp: 75, remedial_policy: rng.pick(["HIGHEST", "CAPPED_KKM", "AVERAGE"]) });
				const members = studentsByGroup[group.id] ?? [];
				const mine = subject === "Matematika" && g === 0;
				// Persona guru: SLM1 final, SLM2 sebagian draf, SAS belum diisi.
				if (mine && ci === 2) continue;
				for (const [si, s] of members.entries()) {
					if (s.status !== "ACTIVE") continue;
					if (mine && ci === 1 && si % 4 === 3) continue;
					if (!mine && ci === 2 && g >= 4) continue;
					const base = 60 + rng.int(0, 38);
					const score = add("grd_scores", {
						component_id: comp.id,
						student_id: s.id,
						score: base,
						letter: base >= 90 ? "A" : base >= 80 ? "B" : base >= 75 ? "C" : "D",
						narrative: base >= 85 ? "Menunjukkan penguasaan sangat baik." : base >= 75 ? "Menguasai sebagian besar materi." : "Perlu pendampingan pada materi pokok.",
						status: mine ? (ci === 0 ? "FINAL" : "DRAFT") : ci === 2 ? "DRAFT" : "FINAL",
					});
					if (base < 75 && rng.chance(0.5)) {
						const newScore = Math.min(100, base + rng.int(5, 18));
						add("grd_remedial_logs", { score_id: score.id, previous_score: base, new_score: newScore, note: "Remedial tes tertulis" });
					}
				}
			}
		}
	});
	const templates = [
		add("rpt_templates", { name: "Rapor Kurikulum Merdeka", format: "ACADEMIC", layout: { kolom: ["mapel", "nilai", "capaian"] } }),
		add("rpt_templates", { name: "Rapor Kokurikuler (8 dimensi profil lulusan)", format: "P5_PROJECT", layout: { dimensi: 8 } }),
		add("rpt_templates", { name: "Rapor Tahfidz", format: "PESANTREN_TAHFIDZ", layout: { kolom: ["surah", "ayat", "predikat"] } }),
		add("rpt_templates", { name: "Rapor Narasi PAUD", format: "PAUD_NARRATIVE", layout: {} }),
		add("rpt_templates", { name: "Laporan Progres Kursus", format: "COURSE_PROGRESS", layout: {} }),
		add("rpt_templates", { name: "KHS Semester", format: "HIGHER_ED_KHS", layout: {} }),
	];
	// Periode pengisian 10 jenis rapor (sama dengan endpoint /academic/report-periods).
	const reportPeriods: [string, string, string, string | null, string, string, string, string | null][] = [
		["Rapor Harian X-1", "HARIAN", activePeriod.id, homeroomGroup.id, "2026-07-20", "2026-12-18", "ACTIVE", "Mulai akhir Juli 2026."],
		["Rapor Mingguan X-1", "MINGGUAN", activePeriod.id, homeroomGroup.id, "2026-07-20", "2026-12-18", "ACTIVE", null],
		["Rapor Bulanan X-1", "BULANAN", activePeriod.id, homeroomGroup.id, "2026-07-20", "2026-11-30", "COMPLETED", "Rekap per bulan dikirim ke wali."],
		["Rapor PTS Ganjil 2026/2027", "PTS", activePeriod.id, null, "2026-09-21", "2026-10-03", "COMPLETED", "Libatkan guru mapel untuk mengunci nilai."],
		["Rapor PAS Ganjil 2026/2027", "PAS", activePeriod.id, null, "2026-12-01", "2026-12-12", "ACTIVE", null],
		["Rapor PAT 2025/2026", "PAT", periods[1]!.id, null, "2026-06-01", "2026-06-12", "COMPLETED", "Arsip tahun ajaran sebelumnya."],
		["Rapor Semester Ganjil 2026/2027", "SEMESTER_GANJIL", activePeriod.id, null, "2026-12-14", "2026-12-19", "DRAFT", "Pembagian rapor 19 Desember 2026."],
		["Rapor Semester Genap 2025/2026", "SEMESTER_GENAP", periods[1]!.id, null, "2026-01-05", "2026-06-20", "COMPLETED", null],
		["Rapor Kenaikan Kelas X-1 ke XI", "KENAIKAN_KELAS", activePeriod.id, homeroomGroup.id, "2027-06-01", "2027-06-15", "DRAFT", "Mengikuti keputusan rapat pleno."],
		["Rapor Projek P5 X-1", "PROJEK", activePeriod.id, homeroomGroup.id, "2026-11-02", "2026-12-05", "ACTIVE", "Tema: kearifan lokal dan kewirausahaan."],
	];
	for (const [name, report_type, period_id, study_group_id, fill_starts_on, fill_ends_on, status, note] of reportPeriods) {
		add("rpt_report_periods", { name, report_type, period_id, semester: String(periods.find((p) => p.id === period_id)?.name).includes("Genap") ? "GENAP" : "GANJIL", study_group_id, fill_starts_on, fill_ends_on, status, note });
	}
	for (const s of activeStudents) {
		const published = String(s.grade).startsWith("XII") || s.id === me.id ? false : rng.chance(0.2);
		const card = add("rpt_cards", { period_id: activePeriod.id, student_id: s.id, template_id: (templates[0] as Row).id, payload: { sakit: rng.int(0, 3), izin: rng.int(0, 2), alpa: rng.int(0, 1), catatan_wali: "Pertahankan semangat belajar." }, status: published ? "PUBLISHED" : "DRAFT", published_at: published ? past(5) : null });
		if (rng.chance(0.03)) add("rpt_dispensations", { card_id: card.id, reason: "Tunggakan administrasi, rapor tetap diberikan atas persetujuan kepala sekolah", valid_until: on(30) });
	}
	for (const s of students.filter((x) => x.status === "GRADUATED").slice(0, 6)) {
		add("rpt_cards", { period_id: (periods[1] as Row).id, student_id: s.id, template_id: (templates[0] as Row).id, payload: {}, status: "PUBLISHED", published_at: "2026-06-20T03:00:00.000Z" });
	}

	// ---------------------------------------------------------------- presensi
	const schoolDays: number[] = [];
	for (let offset = 0; schoolDays.length < 12; offset--) {
		const dow = addDays(DEMO_TODAY, offset).getUTCDay();
		if (dow !== 0 && dow !== 6) schoolDays.push(offset);
	}
	for (const s of activeStudents) {
		for (const offset of schoolDays) {
			const status = rng.weighted([["PRESENT", 86], ["LATE", 5], ["PERMIT", 3], ["SICK", 3], ["ABSENT", 3]] as const);
			const hour = status === "LATE" ? 7 : 6;
			add("mod_attendance", {
				person_id: s.id,
				person_type: "STUDENT",
				attendance_date: on(offset),
				method: rng.weighted([["QR", 5], ["RFID", 3], ["MANUAL", 2]] as const),
				check_in: status === "PRESENT" || status === "LATE" ? at(offset, hour, status === "LATE" ? rng.int(5, 40) : rng.int(20, 59)) : at(offset, 7, 0),
				status,
				check_out: status === "PRESENT" || status === "LATE" ? at(offset, 14, rng.int(0, 30)) : null,
				note: status === "PERMIT" ? "Izin acara keluarga" : status === "SICK" ? "Surat dokter" : null,
				created_at: at(offset, 7, 30),
			});
		}
	}
	for (const e of employees.filter((x) => x.status === "ACTIVE")) {
		for (const offset of schoolDays.slice(0, 8)) {
			const status = rng.weighted([["PRESENT", 90], ["LATE", 5], ["LEAVE", 3], ["SICK", 2]] as const);
			add("mod_attendance", { person_id: e.id, person_type: "GTK", attendance_date: on(offset), method: rng.pick(["GPS", "FINGERPRINT", "QR"]), check_in: at(offset, 6, rng.int(15, 59)), status, latitude: -6.9175, longitude: 107.6191, check_out: at(offset, 15, rng.int(0, 45)), created_at: at(offset, 7, 0) });
		}
	}

	// ---------------------------------------------------------------- persetujuan
	const approvalCats = [
		add("mod_approval_categories", { code: "EXPENSE_CLAIM", name: "Klaim biaya", min_amount_minor: 0 }),
		add("mod_approval_categories", { code: "LEAVE", name: "Cuti pegawai", min_amount_minor: 0 }),
		add("mod_approval_categories", { code: "SK_REVIEW", name: "Penerbitan SK pegawai", min_amount_minor: 0 }),
		add("mod_approval_categories", { code: "INVOICE_ADJUSTMENT", name: "Void / credit note tagihan", min_amount_minor: 0 }),
		add("mod_approval_categories", { code: "PURCHASE", name: "Pengadaan barang", min_amount_minor: 500_000_00 }),
		add("mod_approval_categories", { code: "NEW_STUDENT", name: "Pendaftaran peserta didik baru", min_amount_minor: 0 }),
	];
	for (const cat of approvalCats) {
		add("mod_approval_steps", { category_id: cat.id, step_order: 1, approver_role: cat.code === "PURCHASE" ? "TREASURER" : "PRINCIPAL" });
		if (cat.code !== "LEAVE" && cat.code !== "NEW_STUDENT") add("mod_approval_steps", { category_id: cat.id, step_order: 2, approver_role: cat.code === "SK_REVIEW" ? "FOUNDATION_ADMIN" : "INSTITUTION_ADMIN" });
	}
	function approval(code: string, module: string, entityId: string, status: string, requesterId: string, stage = 1): Row {
		const cat = approvalCats.find((c) => c.code === code) as Row;
		const decided = status === "APPROVED" || status === "REJECTED" || status === "REVISION_REQUESTED";
		return add("mod_approval_requests", {
			module_code: module,
			entity_id: entityId,
			stage: code,
			status,
			decision_note: status === "REJECTED" ? "Dokumen pendukung belum lengkap." : status === "REVISION_REQUESTED" ? "Mohon lampirkan nota asli." : status === "APPROVED" ? "Disetujui." : null,
			requester_id: requesterId,
			decided_by: decided ? (staffUsers.INSTITUTION_ADMIN as Row).id : null,
			decided_at: decided ? past(20) : null,
			category_id: cat.id,
			current_step: stage,
		});
	}

	// ---------------------------------------------------------------- klaim biaya
	const claimStatus = ["PENDING", "PENDING", "APPROVED", "REJECTED", "PAID", "REIMBURSED_IN_PAYROLL", "PENDING", "APPROVED"];
	const activeEmployees = employees.filter((e) => e.status === "ACTIVE");
	for (let i = 0; i < 24; i++) {
		const emp = i < 4 ? teacher : (rng.pick(activeEmployees) as Row);
		const status = claimStatus[i % claimStatus.length] as string;
		const claim = add("mod_expense_claims", {
			employee_id: emp.id,
			amount_minor: rng.int(5, 120) * 10_000_00,
			receipt_key: `nota/klaim-${i + 1}.jpg`,
			note: rng.pick(["Pembelian ATK kegiatan lomba", "Transport dinas ke Disdik Provinsi", "Konsumsi rapat komite", "Fotokopi soal PAS", "Biaya pendaftaran lomba siswa"]),
			status,
			receipt_sha256: rng.hex(64),
			receipt_number: `NT-${rng.digits(6)}`,
			created_at: past(60),
		});
		const mapped = status === "PAID" || status === "REIMBURSED_IN_PAYROLL" ? "APPROVED" : status;
		const req = approval("EXPENSE_CLAIM", "expenses", claim.id, mapped, (employeeUser[emp.id] as Row).id, status === "PENDING" && i % 2 ? 2 : 1);
		claim.approval_id = req.id;
	}
	(rows("mod_expense_claims")[7] as Row).duplicate_of_claim_id = (rows("mod_expense_claims")[1] as Row).id;

	// ---------------------------------------------------------------- cuti
	const leaveStatus = ["PENDING", "APPROVED", "REJECTED", "APPROVED", "PENDING"];
	for (const e of activeEmployees) {
		for (const type of F.LEAVE_TYPES.slice(0, 2)) add("mod_time_off_balances", { employee_id: e.id, leave_type: type, period: "2026", quota_days: type === "Cuti tahunan" ? 12 : 14, used_days: rng.int(0, 6) });
	}
	for (let i = 0; i < 20; i++) {
		const emp = i < 3 ? teacher : (rng.pick(activeEmployees) as Row);
		const start = rng.int(-40, 30);
		const status = leaveStatus[i % leaveStatus.length] as string;
		const reqRow = add("mod_leave_requests", { employee_id: emp.id, leave_type: rng.pick(F.LEAVE_TYPES), start_date: on(start), end_date: on(start + rng.int(0, 4)), reason: rng.pick(["Keperluan keluarga", "Pemulihan pascaoperasi", "Menghadiri wisuda anak", "Sakit demam berdarah"]), status, decided_by: status === "PENDING" ? null : (staffUsers.INSTITUTION_ADMIN as Row).id, created_at: at(start - 5, 9) });
		reqRow.approval_id = approval("LEAVE", "time_off", reqRow.id, status, (employeeUser[emp.id] as Row).id).id;
		if (status === "APPROVED" && /Guru/.test(String(emp.position))) {
			add("mod_substitute_triggers", { leave_request_id: reqRow.id, employee_id: emp.id, start_date: reqRow.start_date, end_date: reqRow.end_date, status: rng.pick(["OPEN", "ASSIGNED", "CLOSED"]) });
		}
	}
	for (const e of employees.filter((x) => x.status === "PENDING_SK" || x.status === "REJECTED_SK")) {
		approval("SK_REVIEW", "employees", e.id, e.status === "PENDING_SK" ? "PENDING" : "REJECTED", (staffUsers.HR as Row).id);
	}

	// ---------------------------------------------------------------- tagihan
	const months: [string, string, number][] = [
		["2026-10", "Oktober 2026", -70],
		["2026-11", "November 2026", -40],
		["2026-12", "Desember 2026", -10],
	];
	const wallets: Record<string, Row> = {};
	let invoiceSeq = 0;
	function invoice(s: Row, title: string, total: number, status: string, createdDays: number, dueDays: number): Row {
		invoiceSeq++;
		const paid = status === "PAID" ? total : status === "PARTIAL" ? Math.round(total / 2 / 1000_00) * 1000_00 : status === "CREDITED" ? 0 : 0;
		const inv = add("mod_invoices", {
			invoice_number: `INV/2026/${String(invoiceSeq).padStart(5, "0")}`,
			student_id: s.id,
			total_minor: total,
			paid_minor: paid,
			status,
			channel: paid > 0 ? rng.pick(["VA", "QRIS", "CASH", "WALLET"]) : null,
			voided_at: status === "VOID" ? at(createdDays + 5) : null,
			void_reason: status === "VOID" ? "Siswa mendapat beasiswa penuh" : null,
			title,
			due_on: on(dueDays),
			created_at: at(createdDays, 9),
		});
		add("mod_invoice_ledgers", { invoice_id: inv.id, label: title, amount_minor: total - (title.startsWith("SPP") ? 50_000_00 : 0) });
		if (title.startsWith("SPP")) add("mod_invoice_ledgers", { invoice_id: inv.id, label: "Iuran kegiatan OSIS", amount_minor: 50_000_00 });
		if (paid > 0) {
			const channel = String(inv.channel);
			add("mod_invoice_payments", { invoice_id: inv.id, amount_minor: paid, channel, reference: channel === "VA" ? `8808${rng.digits(12)}` : channel === "QRIS" ? `QR${rng.digits(10)}` : null, idempotency_key: rng.uuid(), paid_by_user_id: (staffUsers.FINANCE as Row).id, paid_at: at(createdDays + rng.int(1, 12), rng.int(8, 15)) });
		}
		if (status === "VOID" || status === "CREDITED") {
			add("mod_invoice_adjustments", { invoice_id: inv.id, kind: status === "VOID" ? "VOID" : "CREDIT_NOTE", amount_minor: status === "VOID" ? null : total, reason: status === "VOID" ? "Beasiswa penuh semester ganjil" : "Kelebihan bayar dikembalikan ke dompet", refund_wallet_id: null, approval_id: null, requested_by_user_id: (staffUsers.FINANCE as Row).id, status: "APPLIED", applied_at: at(createdDays + 6) });
		}
		return inv;
	}
	for (const s of students.filter((x) => x.status !== "GRADUATED")) {
		const fee = String(s.grade).startsWith("XII") ? 850_000_00 : 750_000_00;
		months.forEach(([, label, createdDays], mi) => {
			let status: string;
			if (s.id === me.id) status = ["PAID", "PARTIAL", "UNPAID"][mi] as string;
			else if (s.id === sibling.id) status = ["PAID", "PAID", "UNPAID"][mi] as string;
			else if (mi === 0) status = rng.weighted([["PAID", 85], ["PARTIAL", 5], ["UNPAID", 5], ["VOID", 3], ["CREDITED", 2]] as const);
			else if (mi === 1) status = rng.weighted([["PAID", 60], ["PARTIAL", 15], ["UNPAID", 22], ["VOID", 3]] as const);
			else status = rng.weighted([["PAID", 25], ["PARTIAL", 10], ["UNPAID", 65]] as const);
			invoice(s, `SPP ${label}`, fee, status, createdDays, createdDays + 20);
		});
	}
	invoice(me, "Uang Kegiatan Study Tour", 1_250_000_00, "UNPAID", -5, 25);
	invoice(sibling, "Seragam Olahraga", 185_000_00, "PAID", -50, -30);
	const pendingAdjInvoice = rows("mod_invoices").find((x) => x.status === "PAID" && x.student_id !== me.id) as Row;
	const adjReq = approval("INVOICE_ADJUSTMENT", "invoicing", pendingAdjInvoice.id, "PENDING", (staffUsers.FINANCE as Row).id);
	add("mod_invoice_adjustments", { invoice_id: pendingAdjInvoice.id, kind: "CREDIT_NOTE", amount_minor: 100_000_00, reason: "Diskon saudara kandung", refund_wallet_id: null, approval_id: adjReq.id, requested_by_user_id: (staffUsers.FINANCE as Row).id, status: "PENDING", applied_at: null });
	const rejected = rows("mod_invoices").find((x) => x.status === "UNPAID" && x.student_id !== me.id) as Row;
	add("mod_invoice_adjustments", { invoice_id: rejected.id, kind: "VOID", amount_minor: null, reason: "Salah input nominal", refund_wallet_id: null, approval_id: approval("INVOICE_ADJUSTMENT", "invoicing", rejected.id, "REJECTED", (staffUsers.FINANCE as Row).id).id, requested_by_user_id: (staffUsers.FINANCE as Row).id, status: "REJECTED", applied_at: null });

	// ---------------------------------------------------------------- kartu identitas & dompet
	const cardTemplates = [
		add("mod_id_card_templates", { name: "Kartu Pelajar 2026", size_code: "CR80", front_json: { warna: "#0F766E", foto: true, qr: false }, back_json: { qr: true, tata_tertib: true } }),
		add("mod_id_card_templates", { name: "Kartu Pegawai", size_code: "CR80", front_json: { warna: "#0F172A", foto: true }, back_json: { qr: true } }),
		add("mod_id_card_templates", { name: "Kartu Perpustakaan", size_code: "A7", front_json: { warna: "#1E293B" }, back_json: { barcode: true } }),
	];
	function card(holder: Row, kind: "STUDENT" | "GTK", status: string, version = 1): Row {
		return add("mod_id_cards", { template_id: (cardTemplates[kind === "STUDENT" ? 0 : 1] as Row).id, person_id: holder.id, holder_name: holder.full_name, card_uid: `04${rng.hex(12).toUpperCase()}`, qr_payload: `POSTREN:${kind}:${holder.id.slice(0, 8)}`, status, issued_at: past(300, 30), card_version: version, qr_token: rng.hex(64), valid_until: kind === "STUDENT" ? "2027-07-31" : "2027-12-31" });
	}
	for (const [i, s] of activeStudents.entries()) {
		if (i === 3) card(s, "STUDENT", "REVOKED", 1);
		card(s, "STUDENT", i === 3 ? "ACTIVE" : "ACTIVE", i === 3 ? 2 : 1);
	}
	for (const s of students.filter((x) => x.status === "GRADUATED")) card(s, "STUDENT", "EXPIRED");
	for (const e of activeEmployees.slice(0, 12)) card(e, "GTK", "ACTIVE");

	const walletOwners: [Row, "STUDENT" | "GTK"][] = [...activeStudents.map((s) => [s, "STUDENT"] as [Row, "STUDENT"]), ...activeEmployees.slice(0, 8).map((e) => [e, "GTK"] as [Row, "GTK"])];
	for (const [owner, type] of walletOwners) {
		const isMe = owner.id === me.id;
		const frozen = !isMe && rng.chance(0.03);
		const locked = !isMe && !frozen && rng.chance(0.03);
		wallets[owner.id] = add("mod_wallets", {
			person_id: owner.id,
			person_type: type,
			balance_minor: isMe ? 87_500_00 : rng.int(0, 60) * 5_000_00,
			card_uid: `04${rng.hex(12).toUpperCase()}`,
			fingerprint_hash: rng.chance(0.4) ? rng.hex(32) : null,
			status: frozen ? "FROZEN" : "ACTIVE",
			pin_hash: rng.hex(32),
			daily_limit_minor: isMe ? 50_000_00 : rng.pick([25_000_00, 50_000_00, 75_000_00, 100_000_00]),
			spent_today_minor: isMe ? 18_000_00 : rng.int(0, 5) * 5_000_00,
			spending_date: on(0),
			pin_failed_count: locked ? 5 : rng.chance(0.1) ? rng.int(1, 2) : 0,
			pin_locked_until: locked ? at(0, 9, 30) : null,
		});
	}
	const walletList = Object.values(wallets);
	const kantin = ["Kantin Bu Siti", "Koperasi Siswa", "Kantin Pak Dedi", "Fotokopi"];
	for (const [i, w] of walletList.entries()) {
		const isMe = w.person_id === me.id;
		const count = isMe ? 18 : i < 40 ? rng.int(3, 9) : rng.int(0, 2);
		for (let n = 0; n < count; n++) {
			const type = n === 0 ? "TOPUP" : rng.weighted([["DEBIT", 70], ["TOPUP", 18], ["TRANSFER_OUT", 5], ["TRANSFER_IN", 4], ["REVERSAL", 3]] as const);
			const amount = type === "TOPUP" ? rng.pick([50_000_00, 100_000_00, 200_000_00]) : type === "DEBIT" ? rng.int(2, 25) * 1_000_00 : rng.int(5, 30) * 1_000_00;
			add("mod_wallet_transactions", { wallet_id: w.id, tx_type: type, amount_minor: amount, reference: type === "DEBIT" ? `${rng.pick(kantin)} · POS-${rng.digits(5)}` : type === "TOPUP" ? rng.pick(["Top-up wali via VA", "Top-up loket TU", "Top-up QRIS"]) : type === "REVERSAL" ? "Koreksi transaksi ganda" : "Transfer antar dompet", actor_user_id: type === "TOPUP" ? (staffUsers.CASHIER as Row).id : null, created_at: at(-n * 2 - rng.int(0, 1), rng.int(7, 15), rng.int(0, 59)) });
		}
	}
	const myWallet = wallets[me.id] as Row;
	const savingsRows = [
		add("mod_savings", { wallet_id: myWallet.id, name: "Tabungan Study Tour", target_minor: 1_250_000_00, saved_minor: 640_000_00 }),
		add("mod_savings", { wallet_id: myWallet.id, name: "Tabungan Qurban", target_minor: 3_000_000_00, saved_minor: 450_000_00 }),
	];
	for (const w of rng.sample(walletList.filter((x) => x.person_id !== me.id), 16)) add("mod_savings", { wallet_id: w.id, name: rng.pick(["Tabungan Pendidikan", "Tabungan Study Tour", "Tabungan Qurban", "Tabungan Lebaran"]), target_minor: rng.pick([1_000_000_00, 1_250_000_00, 2_500_000_00]), saved_minor: rng.int(0, 40) * 25_000_00 });
	const wStatus = ["PENDING", "APPROVED", "REJECTED"];
	rows("mod_savings").slice(0, 8).forEach((sv, i) => add("mod_savings_withdrawals", { savings_id: sv.id, wallet_id: sv.wallet_id, amount_minor: rng.int(2, 10) * 50_000_00, status: wStatus[i % 3], authorized_by: (staffUsers.TREASURER as Row).id }));
	void savingsRows;
	add("mod_wallet_mandates", { wallet_id: myWallet.id, guardian_person_id: guardianPerson.id, period_limit_minor: 1_000_000_00, active: true, expires_at: "2027-06-30T16:59:59.000Z", revoked_at: null });
	add("mod_wallet_mandates", { wallet_id: (wallets[sibling.id] as Row).id, guardian_person_id: guardianPerson.id, period_limit_minor: 500_000_00, active: false, expires_at: null, revoked_at: past(30) });
	for (const w of rng.sample(walletList.filter((x) => x.person_type === "STUDENT" && x.person_id !== me.id && x.person_id !== sibling.id), 8)) {
		const g = guardianOf[String(w.person_id)] as Row;
		add("mod_wallet_mandates", { wallet_id: w.id, guardian_person_id: g.id, period_limit_minor: rng.pick([500_000_00, 1_000_000_00]), active: rng.chance(0.75), expires_at: rng.chance(0.5) ? "2027-06-30T16:59:59.000Z" : null, revoked_at: null });
	}

	// ---------------------------------------------------------------- akuntansi
	const coa: [string, string, string][] = [
		["1-1001", "Kas", "ASSET"], ["1-1002", "Bank BSI Operasional", "ASSET"], ["1-1003", "Piutang SPP", "ASSET"], ["1-2001", "Peralatan", "ASSET"],
		["2-1001", "Utang Usaha", "LIABILITY"], ["2-1002", "Dana Titipan Dompet Siswa", "LIABILITY"], ["2-1003", "Pendapatan Diterima di Muka", "LIABILITY"],
		["3-1001", "Aset Neto Tanpa Pembatasan", "EQUITY"], ["3-1002", "Aset Neto Dengan Pembatasan", "EQUITY"],
		["4-1001", "Pendapatan SPP", "REVENUE"], ["4-1002", "Pendapatan Kegiatan", "REVENUE"], ["4-1003", "Dana BOS", "REVENUE"], ["4-1004", "Penjualan Koperasi", "REVENUE"],
		["5-1001", "Beban Gaji", "EXPENSE"], ["5-1002", "Beban Listrik dan Air", "EXPENSE"], ["5-1003", "Beban ATK", "EXPENSE"], ["5-1004", "Beban Kegiatan Siswa", "EXPENSE"], ["5-1005", "Beban Pemeliharaan", "EXPENSE"],
	];
	const accounts = coa.map(([code, name, category]) => add("mod_accounts", { code, name, category }));
	const acc = (code: string) => accounts.find((a) => a.code === code) as Row;
	const journalTemplates: [string, string, string, number][] = [
		["Penerimaan SPP via VA", "1-1002", "4-1001", 12_750_000_00],
		["Pembayaran listrik November", "5-1002", "1-1002", 3_420_000_00],
		["Pembelian ATK", "5-1003", "1-1001", 845_000_00],
		["Pencairan Dana BOS tahap 2", "1-1002", "4-1003", 48_600_000_00],
		["Pembayaran gaji Oktober", "5-1001", "1-1002", 126_400_000_00],
		["Top-up dompet siswa", "1-1002", "2-1002", 9_350_000_00],
		["Penjualan koperasi minggu ke-2", "1-1001", "4-1004", 2_115_000_00],
		["Biaya lomba OSN", "5-1004", "1-1001", 1_500_000_00],
		["Servis AC ruang guru", "5-1005", "1-1001", 750_000_00],
	];
	let jSeq = 0;
	const journals: Row[] = [];
	for (let i = 0; i < 18; i++) {
		const [desc, debit, credit, amount] = journalTemplates[i % journalTemplates.length] as [string, string, string, number];
		jSeq++;
		const created = at(-i * 4 - 1, 10);
		const j = add("mod_journals", { journal_number: `JU/2026/${String(jSeq).padStart(4, "0")}`, description: desc, status: i === 0 || i === 5 ? "DRAFT" : "POSTED", reverses_journal_id: null, reversed_by_journal_id: null, journal_date: created.slice(0, 10), created_at: created });
		add("mod_journal_lines", { journal_id: j.id, account_id: acc(debit).id, debit_minor: amount, credit_minor: 0 });
		add("mod_journal_lines", { journal_id: j.id, account_id: acc(credit).id, debit_minor: 0, credit_minor: amount });
		journals.push(j);
	}
	const toReverse = journals[7] as Row;
	jSeq++;
	const reversal = add("mod_journals", { journal_number: `JU/2026/${String(jSeq).padStart(4, "0")}`, description: `Pembalikan ${String(toReverse.journal_number)}: salah akun`, status: "POSTED", reverses_journal_id: toReverse.id, reversed_by_journal_id: null, journal_date: on(-2), created_at: at(-2, 11) });
	toReverse.reversed_by_journal_id = reversal.id;
	for (const line of rows("mod_journal_lines").filter((l) => l.journal_id === toReverse.id)) add("mod_journal_lines", { journal_id: reversal.id, account_id: line.account_id, debit_minor: line.credit_minor, credit_minor: line.debit_minor });
	for (const [name, amount] of [["Gaji & Tunjangan", 1_560_000_000_00], ["Kegiatan Kesiswaan", 85_000_000_00], ["Pemeliharaan Sarpras", 120_000_000_00], ["ATK & Operasional", 45_000_000_00], ["Pengembangan Guru", 60_000_000_00], ["Daya & Jasa", 48_000_000_00]] as const) {
		add("mod_budgets", { name, period: "2026/2027", amount_minor: amount });
	}

	// ---------------------------------------------------------------- aset, persediaan, kasir
	F.ASSET_NAMES.forEach((name, i) => {
		const status = i === 3 || i === 9 ? "DAMAGED" : i === 12 ? "DISPOSED" : "IN_USE";
		const asset = add("mod_assets", { asset_code: `AST-${String(i + 1).padStart(4, "0")}`, name, purchase_minor: rng.int(2, 150) * 500_000_00 / 10, useful_life_months: rng.pick([36, 48, 60, 96]), acquired_at: on(-rng.int(100, 1400)), status });
		if (status === "DAMAGED") add("mod_asset_tickets", { asset_id: asset.id, note: "Tidak menyala setelah pemadaman listrik.", status: i === 3 ? "OPEN" : "IN_PROGRESS" });
		if (i % 4 === 0) add("mod_asset_tickets", { asset_id: asset.id, note: "Perawatan berkala semester.", status: "CLOSED" });
		if (i % 3 === 0 && status === "IN_USE") {
			const returned = i % 2 === 0;
			const due = rng.int(-10, 10);
			add("mod_asset_loans", { asset_id: asset.id, borrower: F.staffName(rng).name, due_at: at(due, 15), returned_at: returned ? at(due - 1, 14) : null, status: returned ? "RETURNED" : due < 0 ? "OVERDUE" : "LOANED" });
		}
	});
	const warehouses = [add("mod_inventory_warehouses", { code: "GDG-TU", name: "Gudang Tata Usaha" }), add("mod_inventory_warehouses", { code: "GDG-KOP", name: "Gudang Koperasi" }), add("mod_inventory_warehouses", { code: "GDG-KTN", name: "Kantin Sehat" })];
	const items = F.INVENTORY_ITEMS.map(([sku, name, unit]) => {
		const wh = sku.startsWith("ATK") ? warehouses[0] : sku.startsWith("KNT") ? warehouses[2] : warehouses[1];
		const item = add("mod_inventory_items", { warehouse_id: (wh as Row).id, sku, name, unit });
		add("mod_inventory_stock", { item_id: item.id, quantity: sku === "ATK-003" ? 0 : sku === "SRG-002" ? 3 : rng.int(12, 240) });
		return item;
	});
	const prices: Record<string, number> = { "KNT-001": 45_000_00, "KNT-002": 5_000_00, "KNT-003": 12_000_00, "KNT-004": 5_000_00, "ATK-002": 9_000_00, "ATK-004": 3_000_00, "ATK-005": 2_500_00, "BKU-001": 32_000_00, "SRG-001": 185_000_00, "SRG-002": 165_000_00, "ATK-001": 52_000_00, "ATK-003": 85_000_00 };
	for (let i = 0; i < 40; i++) {
		const method = rng.weighted([["CASH", 40], ["QRIS", 20], ["WALLET_CARD", 30], ["WALLET_FINGERPRINT", 10]] as const);
		const lines = rng.sample(items, rng.int(1, 3));
		let total = 0;
		const sale = add("mod_pos_sales", { sale_number: `POS/2026/${String(i + 1).padStart(5, "0")}`, payment_method: method, total_minor: 0, client_nonce: rng.uuid(), synced_at: i < 2 ? null : at(-Math.floor(i / 4), 12, rng.int(0, 59)), status: i === 5 ? "VOIDED" : "COMPLETED", created_at: at(-Math.floor(i / 4), rng.int(7, 13), rng.int(0, 59)) });
		for (const it of lines) {
			const qty = rng.int(1, 3);
			const price = prices[String(it.sku)] ?? 10_000_00;
			total += qty * price;
			add("mod_pos_sale_items", { sale_id: sale.id, item_id: it.id, quantity: qty, price_minor: price, item_name: it.name });
		}
		sale.total_minor = total;
	}

	// ---------------------------------------------------------------- SDM: penilaian, gaji, rekrutmen
	const cycles = [add("mod_appraisal_cycles", { name: "Penilaian Kinerja Guru 2025/2026", period: "2025/2026", status: "CLOSED" }), add("mod_appraisal_cycles", { name: "Penilaian Kinerja Guru 2026/2027", period: "2026/2027", status: "OPEN" })];
	for (const e of activeEmployees.filter((x) => /Guru|Kepala/.test(String(x.position)))) {
		add("mod_appraisals", { cycle_id: (cycles[0] as Row).id, employee_id: e.id, kpi_score: rng.int(72, 98), supervision_note: rng.pick(["Pengelolaan kelas sangat baik.", "Perlu variasi metode pembelajaran.", "Administrasi pembelajaran lengkap."]), status: "FINAL" });
		if (rng.chance(0.7) || e.id === teacher.id) add("mod_appraisals", { cycle_id: (cycles[1] as Row).id, employee_id: e.id, kpi_score: e.id === teacher.id ? 88 : rng.int(70, 97), supervision_note: e.id === teacher.id ? "Supervisi kelas X-1: asesmen diagnostik sudah diterapkan." : null, status: e.id === teacher.id ? "SUBMITTED" : rng.pick(["DRAFT", "SUBMITTED", "FINAL"]) });
	}
	const runs = [add("mod_payroll_runs", { period: "2026-10", status: "POSTED", cutoff_date: "2026-10-25" }), add("mod_payroll_runs", { period: "2026-11", status: "POSTED", cutoff_date: "2026-11-25" }), add("mod_payroll_runs", { period: "2026-12", status: "DRAFT", cutoff_date: "2026-12-25" })];
	for (const run of runs) {
		for (const e of activeEmployees) {
			const base = /Kepala Sekolah/.test(String(e.position)) ? 7_500_000_00 : /Guru|Wakasek/.test(String(e.position)) ? rng.int(32, 52) * 100_000_00 : rng.int(25, 38) * 100_000_00;
			const teaching = /Guru/.test(String(e.position)) ? rng.int(18, 26) : 0;
			const subst = rng.chance(0.2) ? rng.int(1, 4) : 0;
			const expenses = rng.chance(0.1) ? rng.int(1, 6) * 50_000_00 : 0;
			const gross = base + teaching * 35_000_00 + subst * 50_000_00 + expenses;
			const pph = Math.round(gross * 0.025);
			const bpjs = Math.round(base * 0.04);
			add("mod_payslips", { run_id: run.id, employee_id: e.id, base_minor: base, teaching_hours: teaching, substitute_hours: subst, expenses_minor: expenses, employer_bpjs_minor: bpjs, pph21_minor: pph, gross_minor: gross, net_minor: gross - pph });
		}
	}
	const stagesR = ["APPLIED", "SCREENING", "INTERVIEW", "OFFER", "HIRED", "REJECTED"];
	for (let i = 0; i < 24; i++) {
		const p = F.staffName(rng);
		const stage = stagesR[i % stagesR.length] as string;
		const birth = F.birthDate(rng, 23, 35);
		add("mod_applicants", { full_name: p.name, email: F.emailFor(p.name, "gmail.com"), phone: F.phone(rng), position: rng.pick(["Guru Matematika", "Guru Bahasa Inggris", "Staf Tata Usaha", "Guru Informatika", "Musyrif Asrama"]), nik: F.nik(rng, birth, p.gender), birth_date: isoDate(birth), stage, source: rng.pick(["Website", "Instagram", "Referensi guru", "JobStreet", "Bursa kerja kampus"]), converted_employee_id: stage === "HIRED" ? (rng.pick(activeEmployees) as Row).id : null, birth_place: rng.pick(F.CITIES), gender: p.gender, marital_status: rng.pick(["KAWIN", "BELUM KAWIN"]), spouse_name: null, highest_education: rng.pick(["S1 Pendidikan Matematika", "S1 Sastra Inggris", "S1 Informatika", "D3 Administrasi"]), diploma_number: `${rng.digits(5)}/2019`, diploma_key: "lamaran/ijazah.pdf", sd_diploma_key: rng.chance(0.5) ? "lamaran/ijazah-sd.pdf" : null, created_at: past(45) });
	}

	// ---------------------------------------------------------------- surat & tanda tangan
	const signDocs: Row[] = [];
	const docTitles = ["SK Pembagian Tugas Mengajar", "Surat Keterangan Aktif Siswa", "Surat Tugas Lomba OSN", "Ijazah Digital Alumni", "Surat Izin Kegiatan Study Tour", "SK Wali Kelas", "Surat Keterangan Lulus", "Berita Acara Ujian", "Surat Rekomendasi Beasiswa", "Surat Keterangan Pindah"];
	docTitles.forEach((title, i) => {
		const revoked = i === 6;
		signDocs.push(add("mod_sign_documents", { title, sha256_hex: rng.hex(64), verification_url: `https://alhikmah.sch.id/verify/${rng.hex(8)}`, pdf_bytes: null, signed_by: (staffUsers.INSTITUTION_ADMIN as Row).id, signed_at: past(90), status: revoked ? "REVOKED" : "SEALED", ip_address: `10.0.0.${rng.int(2, 200)}`, user_agent: "Mozilla/5.0", revoked_at: revoked ? past(10) : null, revoked_by: revoked ? (staffUsers.INSTITUTION_ADMIN as Row).id : null, revocation_note: revoked ? "Salah nama penerima; diganti dokumen baru." : null, pdf_sha256: rng.hex(64) }));
	});
	const letterStatus = ["DRAFT", "PENDING", "APPROVED", "SIGNED", "SIGNED", "REVOKED"];
	for (let i = 0; i < 14; i++) {
		const status = letterStatus[i % letterStatus.length] as string;
		const doc = status === "SIGNED" || status === "REVOKED" ? (signDocs[i % signDocs.length] as Row) : null;
		add("mod_letters", { letter_number: status === "DRAFT" ? `DRAF-${i + 1}` : `${String(400 + i).padStart(3, "0")}/SMA-AH/${["XI", "XII"][i % 2]}/2026`, title: docTitles[i % docTitles.length], body: `Yang bertanda tangan di bawah ini Kepala SMA Al-Hikmah menerangkan bahwa ${rng.pick(students).full_name as string} adalah benar peserta didik aktif pada tahun pelajaran 2026/2027.`, sign_document_id: doc?.id ?? null, created_by: (staffUsers.INSTITUTION_ADMIN as Row).id, status });
	}
	const skEmployee = activeEmployees[3] as Row;
	skEmployee.sk_letter_id = (rows("mod_letters")[3] as Row).id;

	// ---------------------------------------------------------------- website & blog
	const sites = [add("cms_websites", { name: "Website SMA Al-Hikmah", slug: "sma-alhikmah", custom_domain: "sma.alhikmah.sch.id", theme: "tenang", ssl_status: "ACTIVE", status: "LIVE" }), add("cms_websites", { name: "Microsite PPDB 2027", slug: "ppdb-alhikmah", custom_domain: "ppdb.alhikmah.sch.id", theme: "tenang", ssl_status: "PENDING", status: "DRAFT" }), add("cms_websites", { name: "Website Pondok", slug: "ponpes-alhikmah", custom_domain: "pondok.alhikmah.or.id", theme: "klasik", ssl_status: "FAILED", status: "DRAFT" })];
	const pages: [string, string, string][] = [["beranda", "Beranda", "PUBLISHED"], ["profil", "Profil Sekolah", "PUBLISHED"], ["visi-misi", "Visi & Misi", "PUBLISHED"], ["ppdb", "PPDB 2027/2028", "PUBLISHED"], ["kontak", "Kontak", "PUBLISHED"], ["fasilitas", "Fasilitas", "DRAFT"], ["ekstrakurikuler", "Ekstrakurikuler", "DRAFT"]];
	for (const [slug, title, status] of pages) {
		const page = add("cms_pages", { website_id: (sites[0] as Row).id, slug, title, seo: { description: `${title} — SMA Al-Hikmah Bandung` }, status, published_at: status === "PUBLISHED" ? past(120, 10) : null });
		const blocks: [string, Record<string, unknown>][] = slug === "beranda" ? [["hero", { judul: "Berilmu, Berakhlak, Berprestasi", sub: "Sekolah Islam terpadu di Bandung sejak 1998" }], ["stats", { siswa: 612, guru: 48, prestasi: 127 }], ["text", { isi: "SMA Al-Hikmah memadukan Kurikulum Merdeka dengan pembinaan karakter dan tahfidz." }], ["posts", { jumlah: 3 }], ["cta", { teks: "Daftar PPDB 2027", tautan: "/ppdb" }]] : [["text", { isi: `${title} SMA Al-Hikmah.` }], ["image", { berkas: `web/${slug}.jpg`, alt: title }]];
		blocks.forEach(([block_type, content], position) => add("cms_page_blocks", { page_id: page.id, block_type, content, position }));
	}
	add("cms_pages", { website_id: (sites[1] as Row).id, slug: "beranda", title: "PPDB 2027", seo: {}, status: "DRAFT", published_at: null });
	const cats = ["Prestasi", "Kegiatan", "Pengumuman", "Artikel"].map((name) => add("cms_blog_categories", { website_id: (sites[0] as Row).id, name, slug: name.toLowerCase() }));
	F.BLOG_TITLES.forEach((title, i) => {
		const status = i === 3 ? "DRAFT" : i === 8 ? "DRAFT" : i === 9 ? "ARCHIVED" : "PUBLISHED";
		add("cms_blog_posts", { website_id: (sites[0] as Row).id, category_id: (cats[i % 4] as Row).id, title, slug: title.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/(^-|-$)/g, ""), excerpt: `${title}. ${F.sentence(rng)}`, body: `${title}.\n\n${F.sentence(rng, 3)}\n\n${F.sentence(rng, 2)}`, status, published_at: status === "PUBLISHED" ? at(-i * 6 - 2, 9) : null });
	});

	// ---------------------------------------------------------------- e-learning, modul ajar, CBT
	const courses: Row[] = [];
	groups.forEach((group, g) => {
		for (const subject of TIMETABLE_SUBJECTS.slice(0, 4)) {
			const status = g === 5 && subject === "Fisika" ? "ARCHIVED" : g === 1 && subject === "Kimia" ? "DRAFT" : "ACTIVE";
			const course = add("lms_courses", { study_group_id: group.id, subject, title: `${subject} — ${String(group.name)}`, description: `Ruang kelas daring ${subject} untuk rombel ${String(group.name)}.`, status });
			courses.push(course);
			for (const s of studentsByGroup[group.id] ?? []) if (s.status === "ACTIVE") add("lms_enrollments", { course_id: course.id, student_id: s.id, enrolled_on: "2026-07-20" });
			for (let n = 1; n <= 4; n++) add("lms_lessons", { course_id: course.id, teaching_module_id: null, title: `Pertemuan ${n}: ${["Pengantar", "Konsep inti", "Latihan terbimbing", "Penerapan kontekstual"][n - 1]}`, content: `Materi ${subject} pertemuan ${n}. ${F.sentence(rng, 2)}`, position: n, published_at: at(-60 + n * 10) });
			const assignments = [
				add("lms_assignments", { course_id: course.id, title: `Tugas 1 ${subject}`, instructions: "Kerjakan soal latihan halaman 45 nomor 1–10 dan unggah foto jawaban.", due_at: at(-10, 23, 59), max_score: 100 }),
				add("lms_assignments", { course_id: course.id, title: `Tugas 2 ${subject}`, instructions: "Buat ringkasan materi dalam bentuk peta konsep.", due_at: at(3, 23, 59), max_score: 100 }),
				add("lms_assignments", { course_id: course.id, title: `Proyek ${subject}`, instructions: "Proyek kelompok: presentasi penerapan materi dalam kehidupan sehari-hari.", due_at: at(14, 23, 59), max_score: 100 }),
			];
			for (const s of (studentsByGroup[group.id] ?? []).filter((x) => x.status === "ACTIVE")) {
				for (const [ai, a] of assignments.entries()) {
					const roll = rng.next();
					let status: string;
					if (ai === 0) status = roll < 0.55 ? "GRADED" : roll < 0.75 ? "SUBMITTED" : roll < 0.88 ? "LATE" : "ASSIGNED";
					else if (ai === 1) status = roll < 0.4 ? "SUBMITTED" : "ASSIGNED";
					else status = "ASSIGNED";
					if (s.id === me.id) status = ["GRADED", "SUBMITTED", "ASSIGNED"][ai] as string;
					add("lms_submissions", { assignment_id: a.id, student_id: s.id, submitted_at: status === "ASSIGNED" ? null : status === "LATE" ? at(-8, 20) : at(-11, 19), answer_text: status === "ASSIGNED" ? null : "Jawaban terlampir.", file_key: status === "ASSIGNED" ? null : "tugas/jawaban.jpg", score: status === "GRADED" ? rng.int(65, 100) : null, feedback: status === "GRADED" ? "Langkah pengerjaan sudah runtut." : null, status });
				}
			}
			add("lms_class_announcements", { course_id: course.id, title: "Jadwal remedial", body: "Remedial Sumatif Lingkup Materi 1 dilaksanakan Senin depan pukul 13.00.", created_at: past(10) });
			add("lms_quizzes", { course_id: course.id, title: `Kuis ${subject} Bab 1`, quiz_type: "QUIZ", kktp: 75, question_count: 10 });
			if (g < 2) add("lms_quizzes", { course_id: course.id, title: `Remedial ${subject} Bab 1`, quiz_type: "REMEDIAL", kktp: 75, question_count: 5 });
		}
	});
	const tmStatus = ["DRAFT", "SUBMITTED", "APPROVED", "PUBLISHED"];
	for (let i = 0; i < 12; i++) {
		const sched = (i < 5 ? mySchedules[i % mySchedules.length] : rng.pick(schedules)) as Row;
		const status = tmStatus[i % 4] as string;
		const lesson = status === "PUBLISHED" ? rows("lms_lessons").find((l) => courses.some((c) => c.id === l.course_id && c.study_group_id === sched.study_group_id)) : undefined;
		add("cur_teaching_modules", { schedule_id: sched.id, study_group_id: sched.study_group_id, subject: sched.subject, title: `Modul Ajar ${String(sched.subject)}: ${rng.pick(["Fungsi Kuadrat", "Teks Eksposisi", "Hukum Newton", "Sistem Periodik", "Ekosistem", "Perjuangan Kemerdekaan", "Persamaan Linear", "Statistika"])}`, content: { tujuan: "Peserta didik mampu menjelaskan konsep dan menerapkannya.", asesmen: ["diagnostik", "formatif", "sumatif"], langkah: ["Pembuka (10 menit)", "Inti (60 menit)", "Penutup (20 menit)"] }, status, published_lesson_id: lesson?.id ?? null });
	}
	const banks = [
		add("cbt_question_banks", { name: "Bank Soal Matematika X", subject: "Matematika", shared_with_foundation: true }),
		add("cbt_question_banks", { name: "Bank Soal Bahasa Indonesia X", subject: "Bahasa Indonesia", shared_with_foundation: false }),
		add("cbt_question_banks", { name: "Bank Soal Fisika XI", subject: "Fisika", shared_with_foundation: false }),
	];
	const qTypes = ["SINGLE_CHOICE", "SINGLE_CHOICE", "SINGLE_CHOICE", "MULTIPLE_CHOICE", "MATCHING", "SHORT_ANSWER", "ESSAY"];
	const mathQ = [
		["Nilai x yang memenuhi 2x + 5 = 17 adalah …", ["4", "5", "6", "7"], "C"],
		["Akar-akar persamaan x² − 5x + 6 = 0 adalah …", ["1 dan 6", "2 dan 3", "−2 dan −3", "−1 dan 6"], "B"],
		["Gradien garis yang melalui titik (1, 2) dan (3, 8) adalah …", ["2", "3", "4", "6"], "B"],
		["Pilih semua bilangan prima.", ["2", "9", "11", "15"], "A,C"],
		["Pasangkan fungsi dengan grafiknya.", ["f(x)=x² → parabola", "f(x)=2x → garis"], "1-a,2-b"],
		["Hasil dari 3⁴ adalah …", [], "81"],
		["Jelaskan langkah menentukan titik puncak fungsi kuadrat.", [], ""],
	] as const;
	for (const [bi, bank] of banks.entries()) {
		for (let i = 0; i < 7; i++) {
			const [prompt, options, key] = mathQ[i] as (typeof mathQ)[number];
			add("cbt_questions", { bank_id: bank.id, question_type: qTypes[i], prompt: bi === 0 ? prompt : `${String(bank.subject)} — soal ${i + 1}: ${prompt}`, options: [...options], answer_key: key, media_key: i === 2 ? "soal/grafik.png" : null });
		}
	}
	const exams = [
		add("cbt_exams", { bank_id: (banks[0] as Row).id, title: "Asesmen Sumatif Akhir Semester Matematika X", starts_at: at(0, 7, 30), ends_at: at(0, 9, 30), duration_minutes: 90, mode: "ONLINE", token: "MTK7XQ" }),
		add("cbt_exams", { bank_id: (banks[0] as Row).id, title: "Kuis Harian Fungsi Kuadrat", starts_at: at(-14, 8), ends_at: at(-14, 9), duration_minutes: 30, mode: "ONLINE", token: "FKQ21A" }),
		add("cbt_exams", { bank_id: (banks[1] as Row).id, title: "ASAS Bahasa Indonesia X", starts_at: at(3, 7, 30), ends_at: at(3, 9, 30), duration_minutes: 90, mode: "LAN_SYNC", token: "BIN4XZ" }),
		add("cbt_exams", { bank_id: (banks[2] as Row).id, title: "Ulangan Fisika XI Bab Gerak", starts_at: at(-3, 10), ends_at: at(-3, 11, 30), duration_minutes: 60, mode: "ONLINE", token: "FIS9GR" }),
	];
	const sessionPlan: [number, number, string][] = [
		[0, 0, "OPEN"], [0, 1, "OPEN"], [1, 0, "CLOSED"], [1, 1, "CLOSED"], [2, 0, "SCHEDULED"], [2, 1, "SCHEDULED"], [3, 2, "CLOSED"], [3, 3, "CLOSED"],
	];
	const questions = rows("cbt_questions");
	for (const [ei, gi, status] of sessionPlan) {
		const exam = exams[ei] as Row;
		const group = groups[gi] as Row;
		const session = add("cbt_exam_sessions", { exam_id: exam.id, study_group_id: group.id, room: `Lab Komputer ${gi + 1}`, mode: exam.mode, status });
		if (status === "SCHEDULED") continue;
		for (const s of (studentsByGroup[group.id] ?? []).filter((x) => x.status === "ACTIVE")) {
			const isMe = s.id === me.id;
			let aStatus: string;
			if (status === "OPEN") aStatus = isMe ? "NONE" : rng.weighted([["IN_PROGRESS", 60], ["SUBMITTED", 25], ["NONE", 15]] as const);
			else aStatus = rng.weighted([["GRADED", 80], ["SUBMITTED", 20]] as const);
			if (aStatus === "NONE") continue;
			const attempt = add("cbt_student_attempts", { session_id: session.id, student_id: s.id, started_at: String(exam.starts_at), submitted_at: aStatus === "IN_PROGRESS" ? null : at(status === "OPEN" ? 0 : -14, 8, rng.int(40, 59)), score: aStatus === "GRADED" ? rng.int(55, 100) : null, status: aStatus });
			const bankQs = questions.filter((q) => q.bank_id === exam.bank_id);
			for (const q of bankQs.slice(0, aStatus === "IN_PROGRESS" ? rng.int(1, 5) : bankQs.length)) add("cbt_attempt_answers", { attempt_id: attempt.id, question_id: q.id, answer: q.question_type === "ESSAY" ? "Menentukan sumbu simetri lalu substitusi ke fungsi." : String(q.answer_key || "A"), is_correct: q.question_type === "ESSAY" ? null : rng.chance(0.75) });
			if (rng.chance(0.12)) add("cbt_anti_cheat_events", { attempt_id: attempt.id, event_type: rng.pick(["TAB_SWITCH", "FULLSCREEN_EXIT", "COPY_ATTEMPT", "MULTIPLE_DEVICE"]), detail: rng.pick(["Berpindah tab 2 kali", "Keluar layar penuh 14 detik", "Mencoba menyalin teks soal"]) });
		}
		if (status === "CLOSED") add("cbt_proctor_reports", { session_id: session.id, notes: "Ujian berjalan tertib. 1 peserta terlambat 10 menit karena kendala perangkat.", signed_document_key: rng.chance(0.5) ? "cbt/berita-acara.pdf" : null });
	}

	// ---------------------------------------------------------------- perpustakaan
	const books = F.BOOKS.map(([title, author, publisher], i) => add("lib_catalog_books", { title, author, publisher, published_year: rng.int(2005, 2024), isbn: `978-602-${rng.digits(4)}-${rng.digits(2)}-${rng.digits(1)}`, ddc: ["899.221", "899.221", "899.221", "899.221", "510", "530", "959.8", "297.1", "158.1", "188", "899.221", "899.221", "500", "005.133", "297.4", "540", "570", "428"][i] }));
	const copies: Row[] = [];
	for (const book of books) {
		const n = rng.int(2, 5);
		for (let i = 0; i < n; i++) copies.push(add("lib_book_copies", { book_id: book.id, barcode: `PUS${rng.digits(7)}`, status: "AVAILABLE" }));
	}
	(copies[2] as Row).status = "LOST";
	(copies[9] as Row).status = "DAMAGED";
	const loanable = copies.filter((c) => c.status === "AVAILABLE");
	for (let i = 0; i < 26; i++) {
		const copy = loanable[i] as Row;
		const s = i < 3 ? me : (rng.pick(activeStudents) as Row);
		const borrowed = i === 0 ? -20 : i === 1 ? -6 : i === 2 ? -40 : -rng.int(1, 30);
		const due = borrowed + 14;
		const returned = i === 2 || (i > 2 && rng.chance(0.45));
		const late = !returned && due < 0;
		const lateDays = returned ? Math.max(0, rng.int(-3, 4)) : Math.max(0, -due);
		if (!returned) copy.status = "LOANED";
		add("lib_circulations", { copy_id: copy.id, student_id: s.id, borrowed_on: on(borrowed), due_on: on(due), returned_on: returned ? on(due + (lateDays > 0 ? lateDays : -rng.int(0, 3))) : null, fine_amount: 0, fine_amount_minor: returned && lateDays > 0 ? lateDays * 1_000_00 : 0, status: returned ? "RETURNED" : late ? "OVERDUE" : "LOANED" });
	}
	const ebooks = books.slice(0, 8).map((b, i) => add("lib_ebooks", { book_id: b.id, title: b.title, format: i % 3 === 0 ? "EPUB" : "PDF", file_key: `ebook/${String(b.title).toLowerCase().replace(/[^a-z0-9]+/g, "-")}.${i % 3 === 0 ? "epub" : "pdf"}` }));
	for (let i = 0; i < 30; i++) add("lib_ebook_read_logs", { ebook_id: (ebooks[i % ebooks.length] as Row).id, student_id: (i < 4 ? me : rng.pick(activeStudents)).id, read_at: past(30, 0) });

	// ---------------------------------------------------------------- BK
	const caseStatus = ["OPEN", "MONITORING", "CLOSED"];
	const counselorUser = employeeUser[(counselors[0] as Row).id] as Row;
	for (let i = 0; i < 12; i++) {
		const s = i === 0 ? me : (rng.pick(activeStudents) as Row);
		const c = add("bk_cases", { student_id: s.id, severity: ["LOW", "MEDIUM", "HIGH"][i % 3], summary: i === 0 ? "Penurunan nilai Matematika dan sering terlambat; perlu pendampingan belajar." : rng.pick(["Konflik dengan teman sekelas", "Kesulitan beradaptasi di asrama", "Motivasi belajar menurun", "Indikasi perundungan daring", "Masalah keluarga berdampak ke kehadiran"]), status: caseStatus[i % 3], share_with_guardian: i === 0 || rng.chance(0.4), counselor_user_id: counselorUser.id });
		if (i < 4) add("bk_case_access", { case_id: c.id, user_id: (employeeUser[teacher.id] as Row).id, granted_by: counselorUser.id, granted_at: past(20), expires_at: i === 3 ? at(-1) : at(30) });
	}
	const sessionStatus = ["REQUESTED", "SCHEDULED", "DONE", "CANCELLED"];
	const triggers = ["BOOKING", "ATTENDANCE_ALERT", "DISCIPLINE_ALERT", "GRADE_DROP"];
	for (let i = 0; i < 16; i++) {
		const s = i < 3 ? me : (rng.pick(activeStudents) as Row);
		const status = i === 0 ? "SCHEDULED" : i === 1 ? "DONE" : i === 2 ? "REQUESTED" : (sessionStatus[i % 4] as string);
		add("bk_sessions", { student_id: s.id, counselor_employee_id: (counselors[i % 2] as Row).id, trigger_source: triggers[i % 4], scheduled_at: status === "REQUESTED" ? null : at(status === "DONE" ? -rng.int(2, 20) : rng.int(1, 7), rng.int(9, 14)), status, notes: status === "DONE" ? "Siswa terbuka bercerita; disepakati jadwal belajar mandiri." : null, share_with_guardian: i === 1 || rng.chance(0.3) });
	}
	for (let i = 0; i < 6; i++) add("bk_home_visits", { student_id: rng.pick(activeStudents).id, visited_on: on(-rng.int(5, 60)), findings: "Orang tua mendukung; anak membantu usaha keluarga sepulang sekolah." });
	for (let i = 0; i < 10; i++) add("bk_interest_assessments", { student_id: (i === 0 ? me : rng.pick(activeStudents)).id, instrument: rng.pick(["RIASEC", "Tes Minat Jurusan", "AKPD"]), result: { dominan: rng.pick(["Investigatif", "Sosial", "Artistik", "Realistis"]), saran: rng.pick(["Teknik", "Pendidikan", "Kesehatan", "Desain"]) } });
	const summonLevels = ["CALL", "SP1", "SP2", "SP3"];
	for (let i = 0; i < 6; i++) add("bk_parent_summons", { student_id: (i === 0 ? me : rng.pick(activeStudents)).id, level: summonLevels[i % 4], reason: rng.pick(["Akumulasi poin pelanggaran 50", "Ketidakhadiran 5 hari tanpa keterangan", "Koordinasi pendampingan belajar"]), issued_on: on(-rng.int(3, 45)) });

	// ---------------------------------------------------------------- kesiswaan
	for (let i = 0; i < 40; i++) {
		const s = i < 4 ? me : (rng.pick(activeStudents) as Row);
		const [category, points] = F.DISCIPLINE[i < 4 ? [0, 1, 7, 2][i] as number : rng.int(0, F.DISCIPLINE.length - 1)] as (typeof F.DISCIPLINE)[number];
		add("saf_discipline_points", { student_id: s.id, points, category, note: points < 0 ? "Juara 2 lomba debat tingkat kota" : null, recorded_on: on(-rng.int(1, 60)) });
	}
	for (let i = 0; i < 6; i++) add("saf_warning_letters", { student_id: rng.pick(activeStudents).id, level: ["SP1", "SP2", "SP3"][i % 3], reason: "Akumulasi poin pelanggaran melewati batas", issued_on: on(-rng.int(3, 60)), signed_document_key: i % 2 ? "sp/ttd.pdf" : null });
	const elections = [
		add("saf_evote_elections", { title: "Pemilihan Ketua OSIS 2026/2027", starts_at: at(0, 7), ends_at: at(0, 15), status: "OPEN" }),
		add("saf_evote_elections", { title: "Pemilihan Ketua MPK 2026/2027", starts_at: at(-30, 7), ends_at: at(-30, 15), status: "PUBLISHED" }),
		add("saf_evote_elections", { title: "Pemilihan Ketua Kelas X-1", starts_at: at(-60, 7), ends_at: at(-60, 12), status: "CLOSED" }),
		add("saf_evote_elections", { title: "Pemilihan Ketua Rohis 2027", starts_at: at(20, 7), ends_at: at(20, 15), status: "DRAFT" }),
	];
	const candidates = ["Paslon 1 — Fikri & Alya", "Paslon 2 — Raka & Najwa", "Paslon 3 — Daffa & Syifa"];
	for (const [ei, election] of elections.entries()) {
		if (election.status === "DRAFT") continue;
		const voters = ei === 2 ? (studentsByGroup[homeroomGroup.id] ?? []).filter((s) => s.status === "ACTIVE") : activeStudents;
		for (const s of voters) {
			const voted = s.id === me.id ? ei !== 0 : election.status === "OPEN" ? rng.chance(0.55) : rng.chance(0.9);
			add("saf_evote_voter_roll", { election_id: election.id, student_id: s.id, has_voted: voted });
			if (voted) add("saf_evote_ballots", { election_id: election.id, candidate_ref: rng.weighted([[candidates[0], 45], [candidates[1], 35], [candidates[2], 20]] as const), cast_at: at(ei === 0 ? 0 : -30, rng.int(7, 14), rng.int(0, 59)) });
		}
	}
	F.EXTRACURRICULARS.forEach((name, i) => add("saf_extracurriculars", { name, coach_employee_id: (rng.pick(activeEmployees) as Row).id, schedule_note: `${["Senin", "Selasa", "Rabu", "Kamis", "Jumat", "Sabtu"][i % 6]}, 15.30–17.00` }));
	add("saf_student_orgs", { name: "OSIS SMA Al-Hikmah", org_type: "OSIS", period_label: "2026/2027" });

	// ---------------------------------------------------------------- industri
	const partners = F.COMPANIES.slice(0, 8).map((name, i) => add("ind_partners_dudi", { name, sector: F.SECTORS[i % F.SECTORS.length], mou_number: i % 3 === 2 ? null : `MOU/${rng.digits(3)}/SMA-AH/2026`, mou_signed_on: i % 3 === 2 ? null : on(-rng.int(30, 400)), mou_document_key: i % 3 === 2 ? null : "mou/dokumen.pdf" }));
	const pklStatus = ["PLANNED", "ACTIVE", "ACTIVE", "COMPLETED"];
	const pklStudents = activeStudents.filter((s) => String(s.grade).startsWith("XI ")).slice(0, 12);
	pklStudents.forEach((s, i) => {
		const status = pklStatus[i % 4] as string;
		const placement = add("ind_pkl_placements", { partner_id: (partners[i % partners.length] as Row).id, student_id: s.id, starts_on: status === "PLANNED" ? on(20) : status === "COMPLETED" ? on(-120) : on(-30), ends_on: status === "PLANNED" ? on(110) : status === "COMPLETED" ? on(-30) : on(60), mentor_name: F.personName(rng).name, status });
		if (status === "PLANNED") return;
		for (let d = 0; d < 5; d++) {
			const validated = status === "COMPLETED" || d > 1;
			add("ind_pkl_daily_journals", { placement_id: placement.id, journal_date: on(-d - 1), activity: rng.pick(["Membantu instalasi jaringan kantor", "Input data pelanggan", "Mengikuti briefing pagi dan pelatihan K3", "Merakit dan menguji perangkat", "Mendampingi teknisi kunjungan lapangan"]), photo_key: "pkl/foto.jpg", latitude: -6.9, longitude: 107.6, validation_token: rng.hex(32), validated_at: validated ? at(-d, 17) : null, status: validated ? "VALIDATED" : "PENDING" });
		}
	});
	["Staf IT Support", "Admin Gudang", "Kasir Minimarket", "Teknisi Jaringan", "Customer Service Bank"].forEach((title, i) => add("ind_bkk_jobs", { title, company: (partners[i] as Row).name, description: "Lulusan SMA/SMK sederajat, komunikatif, bersedia shift.", closes_on: on(i === 4 ? -3 : rng.int(5, 40)), status: i === 4 ? "CLOSED" : "OPEN" }));

	// ---------------------------------------------------------------- PPDB
	const waves = [
		add("ppdb_waves", { name: "Gelombang 1 — Prestasi", track: "PRESTASI", opens_on: on(-40), closes_on: on(-5), quota: 40, form_fee_minor: 150_000_00, status: "CLOSED" }),
		add("ppdb_waves", { name: "Gelombang 2 — Reguler", track: "REGULER", opens_on: on(-4), closes_on: on(45), quota: 120, form_fee_minor: 200_000_00, status: "OPEN" }),
		add("ppdb_waves", { name: "Gelombang 3 — Afirmasi", track: "AFIRMASI", opens_on: on(50), closes_on: on(80), quota: 20, form_fee_minor: 0, status: "DRAFT" }),
	];
	const appStatus = ["SUBMITTED", "VERIFIED", "TESTED", "ACCEPTED", "REJECTED", "ENROLLED"];
	for (let i = 0; i < 36; i++) {
		const p = F.personName(rng);
		const birth = F.birthDate(rng, 14, 15);
		const status = i < 18 ? (appStatus[i % 6] as string) : rng.pick(["SUBMITTED", "VERIFIED"]);
		add("ppdb_applications", { wave_id: (waves[i < 18 ? 0 : 1] as Row).id, registration_number: `PPDB27-${String(i + 1).padStart(4, "0")}`, nik: F.nik(rng, birth, p.gender), full_name: p.name, birth_date: isoDate(birth), gender: p.gender, origin_school: `SMP ${rng.pick(["Negeri", "IT", "Islam"])} ${rng.int(1, 40)} ${rng.pick(F.CITIES)}`, guardian_name: F.personName(rng, "L").name, guardian_phone: F.phone(rng), test_score: ["TESTED", "ACCEPTED", "REJECTED", "ENROLLED"].includes(status) ? rng.int(55, 96) : null, status, note: status === "REJECTED" ? "Nilai tes di bawah ambang batas." : null, created_at: past(i < 18 ? 40 : 4, 1) });
	}

	// ---------------------------------------------------------------- lembaga lain & data lintas lembaga
	const ctx: SeedCtx = {
		rng,
		add,
		rows,
		at,
		on,
		past,
		person,
		user,
		inScope,
		scope: () => scopeId,
		sma: { teacher, principal, counselors, employees, employeeUser, staffUsers, students, activeStudents, studentsByGroup, groups, homeroomGroup, me, sibling, guardianPerson, mother, guardianUser, studentUser, activePeriod, periods, levels, curricula, schedules, teacherBySubject, extraTeachers, templates, approval },
	};
	const smp = inScope("unit-smp", () => seedSmp(ctx));
	const pondok = inScope("unit-ponpes", () => seedPondok(ctx));
	const pdf = inScope("unit-pdf", () => seedDiniyah(ctx, pondok, "unit-pdf"));
	const spm = inScope("unit-spm", () => seedDiniyah(ctx, pondok, "unit-spm"));
	const diniyah = inScope("unit-madin", () => seedDiniyah(ctx, pondok, "unit-madin"));
	const stai = inScope("unit-stai", () => seedStai(ctx));
	const lkp = inScope("unit-lkp", () => seedLkp(ctx));
	const units = [smp, pondok, pdf, spm, diniyah, stai, lkp];
	seedFoundation(ctx, units);
	seedCrossUnit(ctx, units);

	// ---------------------------------------------------------------- berkas pribadi & verifikasi pendaftaran
	const adminAccount = staffUsers.INSTITUTION_ADMIN;
	if (adminAccount?.person_id) {
		add("core_person_documents", { person_id: adminAccount.person_id, kind: "PHOTO", file_key: "berkas/foto-siti-rahmawati.jpg", file_name: "foto-siti-rahmawati.jpg", status: "VERIFIED", verified_by: adminAccount.id, verified_at: past(60), note: null });
		add("core_person_documents", { person_id: adminAccount.person_id, kind: "KTP", file_key: "berkas/ktp-siti-rahmawati.jpg", file_name: "ktp-siti-rahmawati.jpg", status: "VERIFIED", verified_by: adminAccount.id, verified_at: past(60), note: null });
	}
	if (me.person_id) {
		add("core_person_documents", { person_id: me.person_id, kind: "PHOTO", file_key: "berkas/foto-rizky.jpg", file_name: "foto-rizky.jpg", status: "VERIFIED", verified_by: (adminAccount as Row).id, verified_at: past(30), note: null });
		add("core_person_documents", { person_id: me.person_id, kind: "KTP", file_key: "berkas/ktp-rizky.jpg", file_name: "ktp-rizky.jpg", status: "VERIFIED", verified_by: (adminAccount as Row).id, verified_at: past(30), note: null });
		add("core_person_documents", { person_id: me.person_id, kind: "KK", file_key: "berkas/kk-rizky.pdf", file_name: "kk-rizky.pdf", status: "VERIFIED", verified_by: (adminAccount as Row).id, verified_at: past(30), note: null });
		add("core_person_documents", { person_id: me.person_id, kind: "AKTA_LAHIR", file_key: "berkas/akta-rizky.pdf", file_name: "akta-rizky.pdf", status: "PENDING", verified_by: null, verified_at: null, note: null });
		add("core_person_documents", { person_id: me.person_id, kind: "IJAZAH", file_key: "berkas/ijazah-rizky.pdf", file_name: "ijazah-rizky.jpg.pdf", status: "VERIFIED", verified_by: (adminAccount as Row).id, verified_at: past(30), note: null });
	}
	const newStudentCategory = rows("mod_approval_categories").find((c) => c.code === "NEW_STUDENT");
	const newStudentRequester = staffUsers.STAFF;
	const newcomer = students[students.length - 1];
	if (newStudentCategory && newStudentRequester && newcomer) {
		add("mod_approval_requests", { scope_type: "INSTITUTION", scope_id: newcomer.scope_id, module_code: "students", entity_id: newcomer.id, stage: "NEW_STUDENT", status: "PENDING", requester_id: newStudentRequester.id, decided_by: null, decided_at: null, category_id: newStudentCategory.id, current_step: 1, created_at: at(-1, 9, 20) });
		add("core_notifications", { audience: "admin", kind: "ACTION", title: `Peserta didik baru: ${String(newcomer.full_name)}`, body: "Menunggu verifikasi Kepala Sekolah.", link: "/demo/admin/modules/approvals/kotak-masuk", role_code: "PRINCIPAL", read_at: null, created_at: at(-1, 9, 21) });
	}

	// ---------------------------------------------------------------- audit, notifikasi, pengumuman
	const auditActions: [string, string, string][] = [
		["invoicing", "INVOICE_CREATED", "mod_invoices"], ["invoicing", "PAYMENT_RECORDED", "mod_invoice_payments"], ["students", "STUDENT_CREATED", "mod_students"], ["employees", "EMPLOYEE_UPDATED", "mod_employees"],
		["approvals", "APPROVAL_DECIDED", "mod_approval_requests"], ["wallet", "WALLET_TOPUP", "mod_wallet_transactions"], ["academic", "SCORE_FINALIZED", "grd_scores"], ["cbt", "SESSION_OPENED", "cbt_exam_sessions"],
		["core", "USER_INVITED", "core_users"], ["core", "MODULE_INSTALLED", "core_modules"], ["core", "LOGIN_FAILED", "core_users"], ["sign", "DOCUMENT_REVOKED", "mod_sign_documents"],
	];
	const actors = Object.values(staffUsers);
	for (let i = 0; i < 90; i++) {
		const [module_code, action, entity] = auditActions[i % auditActions.length] as [string, string, string];
		const sample = rows(entity === "core_modules" ? "core_users" : entity);
		add("core_audit_logs", { user_id: (rng.pick(actors) as Row).id, module_code, action, entity, entity_id: sample.length ? (rng.pick(sample) as Row).id : null, detail: action === "LOGIN_FAILED" ? "Kata sandi salah (percobaan ke-3)" : action === "PAYMENT_RECORDED" ? "Pembayaran VA Rp 750.000" : null, ip_address: `10.10.${rng.int(0, 3)}.${rng.int(2, 250)}`, created_at: at(-Math.floor(i / 6), rng.int(7, 17), rng.int(0, 59)) });
	}
	const notes: [string, string, string, string, number][] = [
		["admin", "ACTION", "6 permintaan persetujuan menunggu", "/demo/admin/modules/approvals/kotak-masuk", 0],
		["admin", "WARNING", "STAI: sinkron PDDIKTI gagal", "/demo/admin/modules/pddikti_connector/sinkronisasi?lembaga=stai", -1],
		["admin", "INFO", "Backup harian selesai", "/demo/admin/server", -1],
		["admin", "WARNING", "Stok Tinta Printer Hitam habis", "/demo/admin/modules/inventory/stok", -2],
		["guru", "ACTION", "8 tugas menunggu dinilai", "/demo/teacher/lms", 0],
		["guru", "INFO", "Jadwal pengganti: Fisika XI IPS 1, Senin", "/demo/teacher/jadwal", -1],
		["guru", "ACTION", "Nilai SLM 2 Matematika X-1 belum final", "/demo/teacher/nilai", -2],
		["siswa", "ACTION", "Ujian ASAS Matematika dibuka hari ini", "/demo/student/ujian", 0],
		["siswa", "INFO", "Tugas 1 Matematika sudah dinilai", "/demo/student/kelas", -1],
		["siswa", "WARNING", "Buku 'Laskar Pelangi' terlambat dikembalikan", "/demo/student/perpustakaan", -2],
		["wali", "ACTION", "Tagihan SPP Desember Rizky belum dibayar", "/demo/guardian/tagihan", 0],
		["wali", "INFO", "Rizky hadir pukul 06.42", "/demo/guardian/kehadiran", 0],
		["wali", "WARNING", "Saldo dompet Rizky di bawah batas harian", "/demo/guardian/dompet", -1],
	];
	for (const [audience, kind, title, link, days] of notes) add("core_notifications", { audience, kind, title, body: null, link, read_at: days < -1 ? at(days, 12) : null, created_at: at(days, 7, 45) });
	add("core_announcements", { title: "Libur semester ganjil 22 Desember – 4 Januari", body: "Kegiatan belajar dimulai kembali Senin, 5 Januari 2027. Rapor dibagikan Sabtu, 19 Desember 2026.", audience: "SEMUA", pinned: true, published_at: at(-2, 9) });
	add("core_announcements", { title: "Pembagian rapor semester ganjil", body: "Wali murid dimohon hadir pukul 08.00 di kelas masing-masing.", audience: "WALI", pinned: false, published_at: at(-1, 10) });
	add("core_announcements", { title: "Pengumpulan nilai akhir paling lambat 15 Desember", body: "Guru mata pelajaran menyelesaikan nilai SAS dan deskripsi capaian di menu Nilai.", audience: "GURU", pinned: true, published_at: at(-3, 8) });
	add("core_announcements", { title: "Pemilihan Ketua OSIS hari ini", body: "Gunakan hak pilihmu di menu E-Vote sampai pukul 15.00.", audience: "SISWA", pinned: false, published_at: at(0, 6, 30) });

	return {
		tables,
		persona: {
			adminUserId: (staffUsers.INSTITUTION_ADMIN as Row).id,
			foundationAdminUserId: (staffUsers.FOUNDATION_ADMIN as Row).id,
			teacherEmployeeId: teacher.id,
			teacherUserId: (employeeUser[teacher.id] as Row).id,
			teacherPersonId: String(teacher.person_id),
			homeroomGroupId: homeroomGroup.id,
			studentId: me.id,
			studentUserId: (studentUser[me.id] as Row).id,
			studentPersonId: String(me.person_id),
			siblingStudentId: sibling.id,
			guardianPersonId: guardianPerson.id,
			guardianUserId: guardianUser.id,
			activePeriodId: activePeriod.id,
			unitId: "unit-sma",
			teacherEmployeeIds: Object.fromEntries([["unit-sma", teacher.id], ...units.filter((u) => u.teacherRow).map((u) => [u.unitId, (u.teacherRow as Row).id])]),
			studentIds: {
				"rizky:unit-sma": me.id,
				"rizky:unit-ponpes": (pondok.personaStudent as Row).id,
				"rizky:unit-pdf": (pdf.personaStudent as Row).id,
				"rizky:unit-spm": (spm.personaStudent as Row).id,
				"rizky:unit-madin": (diniyah.personaStudent as Row).id,
				"fajar:unit-smp": (smp.personaStudent as Row).id,
				"zaki:unit-stai": (stai.personaStudent as Row).id,
				"dina:unit-lkp": (lkp.personaStudent as Row).id,
			},
			studentUserIds: {
				rizky: (studentUser[me.id] as Row).id,
				fajar: String(rows("core_users").find((u) => u.person_id === smp.personaStudent?.person_id)?.id ?? ""),
				zaki: String(rows("core_users").find((u) => u.person_id === stai.personaStudent?.person_id)?.id ?? ""),
				dina: String(rows("core_users").find((u) => u.person_id === lkp.personaStudent?.person_id)?.id ?? ""),
			},
			periodIds: Object.fromEntries([["unit-sma", activePeriod.id], ...units.map((u) => [u.unitId, u.period.id])]),
			homeroomGroupIds: Object.fromEntries([["unit-sma", homeroomGroup.id], ...units.filter((u) => u.extra?.homeroom).map((u) => [u.unitId, (u.extra?.homeroom as Row).id])]),
		},
	};
}
