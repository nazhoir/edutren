// Pendidikan diniyah Al-Hikmah: tiga lembaga sesuai jenisnya — PDF dan SPM berada di pondok
// pesantren, MDT boleh berdiri sendiri. Santri pondok yang sama didaftarkan ulang sebagai santri
// diniyah (orang/NIK sama, baris mod_students dan kelas sendiri), ditambah santri baru.
import type { Row } from "../../core/types";
import type { DiniyahType } from "../units";
import { unitInfo } from "../units";
import * as F from "../faker";
import type { SeedCtx, UnitSeed } from "./ctx";
import { linkGuardian, makeEmployee, makeStudent, pesantrenPredicate } from "./helpers";

const KITABS: [string, string, string, string, string, number][] = [
	["Al-Jurumiyah", "Ibnu Ajurrum", "NAHWU", "ULA", "KLASIKAL", 14],
	["Al-Imrithi", "Syarafuddin Al-Imrithi", "NAHWU", "WUSTHA", "KLASIKAL", 18],
	["Alfiyah Ibnu Malik", "Ibnu Malik", "NAHWU", "ULYA", "BANDONGAN", 80],
	["Al-Amtsilah At-Tashrifiyah", "KH. Ma'shum Ali", "SHOROF", "ULA", "KLASIKAL", 10],
	["Safinatun Najah", "Salim bin Sumair", "FIQIH", "ULA", "SOROGAN", 12],
	["Fathul Qarib", "Ibnu Qasim Al-Ghazi", "FIQIH", "WUSTHA", "BANDONGAN", 20],
	["Aqidatul Awam", "Ahmad Al-Marzuqi", "TAUHID", "ULA", "KLASIKAL", 6],
	["Ta'lim Muta'allim", "Az-Zarnuji", "AKHLAK", "WUSTHA", "BANDONGAN", 13],
	["Arba'in Nawawi", "Imam An-Nawawi", "HADITS", "WUSTHA", "KLASIKAL", 42],
	["Tafsir Jalalain", "Al-Mahalli & As-Suyuthi", "TAFSIR", "ULYA", "BANDONGAN", 114],
	["Tuhfatul Athfal", "Sulaiman Al-Jamzuri", "TAJWID", "ULA", "KLASIKAL", 8],
	["Khulashoh Nurul Yaqin", "Umar Abdul Jabbar", "TARIKH", "WUSTHA", "KLASIKAL", 30],
	["Matan Ar-Rahabiyah", "Muhammad Ar-Rahabi", "FARAIDH", "WUSTHA", "KLASIKAL", 16],
];

/** Jenjang diniyah, berurutan dari bawah (PDF, MDT, dan SPM sama-sama tiga jenjang). */
const LEVELS = ["Ula", "Wustha", "Ulya"] as const;

/** Rentang usia santri baru per jenjang (tahun). */
const AGE: [number, number][] = [[10, 12], [13, 15], [16, 18]];

/** Mapel per jenjang: [nama mapel, kitab | null]. */
const CURRICULUM: Record<string, [string, string | null][]> = {
	Ula: [["Nahwu", "Al-Jurumiyah"], ["Shorof", "Al-Amtsilah At-Tashrifiyah"], ["Fiqih", "Safinatun Najah"], ["Tauhid", "Aqidatul Awam"], ["Tajwid", "Tuhfatul Athfal"], ["Bahasa Arab", "Al-Jurumiyah"]],
	Wustha: [["Nahwu", "Al-Imrithi"], ["Fiqih", "Fathul Qarib"], ["Akhlak", "Ta'lim Muta'allim"], ["Hadits", "Arba'in Nawawi"], ["Tarikh", "Khulashoh Nurul Yaqin"], ["Faraidh", "Matan Ar-Rahabiyah"]],
	Ulya: [["Nahwu", "Alfiyah Ibnu Malik"], ["Fiqih", "Fathul Qarib"], ["Tafsir", "Tafsir Jalalain"], ["Hadits", "Arba'in Nawawi"], ["Akhlak", "Ta'lim Muta'allim"], ["Bahasa Arab", "Alfiyah Ibnu Malik"]],
};

/** Satu pengampu per mapel; Bahasa Arab sengaja ustadz (dipakai contoh mutasi ke STAI). */
const TEACHERS: [string, "L" | "P"][] = [
	["Nahwu", "L"], ["Shorof", "L"], ["Fiqih", "L"], ["Tauhid", "L"], ["Tajwid", "P"], ["Akhlak", "L"], ["Hadits", "L"], ["Tarikh", "L"], ["Faraidh", "L"], ["Tafsir", "L"], ["Bahasa Arab", "L"],
];

const TYPE_META: Record<DiniyahType, { head: string; curriculum: string; framework: string }> = {
	PDF: { head: "Kepala Madrasah Diniyah Formal", curriculum: "Kurikulum Pendidikan Diniyah Formal", framework: "PESANTREN_SALAF" },
	MDT: { head: "Kepala Madrasah Diniyah", curriculum: "Kurikulum Madrasah Diniyah Takmiliyah", framework: "PESANTREN_SALAF" },
	SPM: { head: "Mudir Mu'adalah", curriculum: "Kurikulum Satuan Pendidikan Mu'adalah", framework: "PESANTREN_KMI" },
};

export function seedDiniyah(ctx: SeedCtx, pondok: UnitSeed, unitId: string): UnitSeed {
	const { rng, add, at, on } = ctx;
	const unit = unitInfo(unitId);
	const type = (unit?.diniyahType ?? "MDT") as DiniyahType;
	const meta = TYPE_META[type];
	const domain = `${type.toLowerCase()}.alhikmah.or.id`;
	const periods = [
		add("edu_academic_periods", { name: "2025/2026 Genap (1447 H)", starts_on: "2026-01-05", ends_on: "2026-06-20", is_active: false }),
		add("edu_academic_periods", { name: "2026/2027 Ganjil (1448 H)", starts_on: "2026-07-11", ends_on: "2026-12-19", is_active: true }),
	];
	const period = periods[1] as Row;
	const levels = LEVELS.map((name, i) => add("edu_grade_levels", { name, sequence: i + 1 }));
	const curriculum = add("cur_curricula", { framework_type: meta.framework, name: meta.curriculum, grading_scale_config: { min: 0, max: 100, predikat: { MUMTAZ: 90, JAYYID_JIDDAN: 80, JAYYID: 70, MAQBUL: 60, RASIB: 0 }, bobot: { muhafadzah: 25, syafahi: 25, tahriri: 50 } } });

	// ---------------------------------------------------------------- asatidz
	const employees: Row[] = [];
	const hire = (name: string, gender: "L" | "P", position: string, role: string) => {
		const e = makeEmployee(ctx, { name, gender, position, role, domain });
		employees.push(e.employee);
		return e.employee;
	};
	hire(`Ust. Ahmad Syarifuddin, M.Pd.I. (${type})`, "L", meta.head, "PRINCIPAL");
	hire("Ustz. Nur Hidayah, S.Pd.I.", "P", "Sekretaris Madrasah", "INSTITUTION_ADMIN");
	// Ahmad Fauzi (persona guru) juga mengajar Nahwu di tiap lembaga diniyah — satu orang, banyak lembaga.
	const ahmad = makeEmployee(ctx, { name: String(ctx.sma.teacher.full_name), gender: "L", position: "Ustadz Nahwu", person: ctx.rows("core_persons").find((p) => p.id === ctx.sma.teacher.person_id), user: null, extra: { email: ctx.sma.teacher.email, phone: ctx.sma.teacher.phone, employment_type: "GTY" } }).employee;
	employees.push(ahmad);
	const ustadzBy: Record<string, Row> = { Nahwu: ahmad };
	for (const [subject, gender] of TEACHERS) {
		if (subject === "Nahwu") continue;
		const p = F.personName(rng, gender);
		const title = gender === "L" ? "Ust." : "Ustz.";
		const position = `${gender === "L" ? "Ustadz" : "Ustadzah"} ${subject}`;
		ustadzBy[subject] = hire(`${title} ${p.name}`, gender, position, "TEACHER");
	}

	// ---------------------------------------------------------------- jenjang & kelas (6 kelas)
	const groupSpecs = LEVELS.flatMap((level, li) => [[`${level} A (putra)`, li, "L"], [`${level} B (putri)`, li, "P"]] as [string, number, "L" | "P"][]);
	const groups = groupSpecs.map(([name, li], i) => add("edu_study_groups", { period_id: period.id, grade_level_id: (levels[li] as Row).id, name, group_type: "PRIMARY_HOMEROOM", specialization_id: null, homeroom_employee_id: (Object.values(ustadzBy)[i % TEACHERS.length] as Row).id, quota: 30, curriculum_id: curriculum.id }));
	const groupFor = (li: number, gender: "L" | "P") => groups[groupSpecs.findIndex(([, l, g]) => l === li && g === gender)] as Row;

	// ---------------------------------------------------------------- santri
	const students: Row[] = [];
	const byGroup: Record<string, Row[]> = {};
	let seq = 0;
	const hijriYear = (enrolled: string) => (enrolled >= "2026-06-16" ? 1448 : enrolled >= "2025-06-26" ? 1447 : 1446);
	function enrol(person: Row | undefined, name: string, gender: "L" | "P", li: number, enrolledOn: string, source?: Row): Row {
		seq++;
		const group = groupFor(li, gender);
		const { student } = makeStudent(ctx, { name, gender, minAge: AGE[li][0], maxAge: AGE[li][1], group, grade: String(group.name), nis: `${hijriYear(enrolledOn)}.${String(seq).padStart(4, "0")}`, enrolledOn, domain: `santri.${domain}`, person, user: source ? null : undefined, extra: { religion: "ISLAM" } });
		students.push(student);
		(byGroup[group.id] ??= []).push(student);
		add("edu_study_group_memberships", { study_group_id: group.id, student_id: student.id, primary_period_id: period.id, joined_on: "2026-07-11" });
		if (source) for (const g of ctx.rows("core_guardianships").filter((x) => x.student_id === source.id)) add("core_guardianships", { guardian_person_id: g.guardian_person_id, student_id: student.id, relation: g.relation });
		else linkGuardian(ctx, student);
		return student;
	}
	// Santri pondok yang sama (NIK sama) didaftarkan ulang di diniyah; jenjang dari usia.
	let rizky: Row | undefined;
	for (const s of pondok.students.filter((x) => x.status === "ACTIVE")) {
		const person = ctx.rows("core_persons").find((p) => p.id === s.person_id);
		const age = 2026 - Number(String(s.birth_date).slice(0, 4));
		const li = age >= 16 ? 2 : age >= 13 ? 1 : 0;
		const row = enrol(person, String(s.full_name), s.gender as "L" | "P", li, String(s.enrolled_on ?? "2026-07-11"), s);
		if (pondok.personaStudent && s.id === pondok.personaStudent.id) rizky = row;
	}
	// Santri baru yang tidak mondok, tersebar di tiga jenjang.
	for (const [li, count] of [[0, 5], [1, 3], [2, 2]] as [number, number][]) {
		for (let i = 0; i < count; i++) {
			for (const gender of ["L", "P"] as const) {
				const p = F.personName(rng, gender);
				enrol(undefined, p.name, gender, li, "2026-07-11");
			}
		}
	}

	// ---------------------------------------------------------------- kitab, jadwal, progres, nilai
	const kitabs = KITABS.map(([title, author, field, level, method, chapters]) => add("pst_kitabs", { title, author, field, level, method, total_chapters: chapters }));
	const kitabBy = (title: string) => kitabs.find((k) => k.title === title) as Row;
	const SESSIONS: [number, number][] = [
		[945, 1020],
		[1185, 1260],
	];
	const DAYS = [6, 7, 1, 2, 3, 4];
	const schedules: Row[] = [];
	groups.forEach((group, gi) => {
		const level = LEVELS[(groupSpecs[gi] as [string, number, "L" | "P"])[1]] as string;
		const subjects = CURRICULUM[level] as [string, string | null][];
		let slot = 0;
		for (const day of DAYS) {
			for (const [start, end] of SESSIONS) {
				const [subject, kitab] = subjects[(slot + gi) % subjects.length] as [string, string | null];
				schedules.push(add("edu_schedules", { period_id: period.id, study_group_id: group.id, subject: kitab ? `${subject} (${kitab})` : subject, employee_id: (ustadzBy[subject] as Row).id, day_of_week: day, starts_minute: start, ends_minute: end, room: `Kelas ${level} ${gi % 2 === 0 ? "A" : "B"}` }));
				slot++;
			}
		}
		for (const [subject, kitab] of subjects) {
			if (!kitab) continue;
			const k = kitabBy(kitab);
			let page = 1;
			for (let w = 0; w < 4; w++) {
				const next = page + rng.int(2, 6);
				add("pst_kitab_progress", { kitab_id: k.id, study_group_id: group.id, student_id: null, recorded_on: on(-28 + w * 7), chapter: `Bab ${Math.min(Number(k.total_chapters), w + 3 + gi)}`, page_from: page, page_to: next, teacher_employee_id: (ustadzBy[subject] as Row).id, note: w === 3 ? "Muraja'ah nadzom bersama sebelum imtihan." : null });
				page = next + 1;
			}
		}
	});
	const sorogan = kitabBy("Safinatun Najah");
	const ulaStudents = students.filter((x) => String(x.grade).startsWith("Ula"));
	for (const s of rng.sample(ulaStudents, Math.min(6, ulaStudents.length))) add("pst_kitab_progress", { kitab_id: sorogan.id, study_group_id: null, student_id: s.id, recorded_on: on(-rng.int(1, 10)), chapter: rng.pick(["Fasal Rukun Islam", "Fasal Thaharah", "Fasal Rukun Shalat"]), page_from: rng.int(1, 8), page_to: rng.int(9, 14), teacher_employee_id: (ustadzBy.Fiqih as Row).id, note: "Sorogan: bacaan sudah benar, perlu murad (makna)." });
	const COMPONENTS: [string, number, string][] = [
		["Muhafadzah (hafalan nadzom)", 25, "PRAKTIK"],
		["Imtihan Syafahi (lisan)", 25, "SUMATIF_LM"],
		["Imtihan Tahriri Nisfu Sanah", 50, "SAS"],
	];
	groups.forEach((group, gi) => {
		const level = LEVELS[(groupSpecs[gi] as [string, number, "L" | "P"])[1]] as string;
		const subjects = (CURRICULUM[level] as [string, string | null][]).map(([s, k]) => (k ? `${s} (${k})` : s));
		for (const subject of subjects) {
			for (const [ci, [name, weight, kind]] of COMPONENTS.entries()) {
				const comp = add("grd_components", { study_group_id: group.id, subject, name, weight_pct: weight, kktp: 60, remedial_policy: "HIGHEST", kind, objective_code: null, assessed_on: on(ci === 2 ? -4 : -30 - ci * 10) });
				for (const s of byGroup[group.id] ?? []) {
					const score = rng.int(55, 98);
					add("grd_scores", { component_id: comp.id, student_id: s.id, score, letter: pesantrenPredicate(score), narrative: null, status: "FINAL" });
				}
			}
		}
	});

	add("core_announcements", { title: `Penerimaan santri ${unit?.short ?? "diniyah"} baru dibuka`, body: `Pendaftaran jenjang Ula–Ulya gelombang II dibuka 4–9 Januari 2027 di kantor ${unit?.short ?? "lembaga"}; santri pondok yang sudah terdaftar tidak perlu mendaftar ulang.`, audience: "SEMUA", pinned: false, published_at: at(-3, 8) });

	return { unitId, period, employees, students, groups, teacherRow: ahmad, personaStudent: rizky ?? (students[0] as Row | undefined), extra: { kitabs, schedules, levels, curriculum, homeroom: groups[0] } };
}
