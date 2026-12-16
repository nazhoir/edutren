// Data lintas lembaga tingkat yayasan: penugasan akun (core_context_memberships), nomor induk yayasan &
// lembaga, format penomoran, tahun ajaran/semester, mapel, penugasan mengajar, jam pelajaran, ruang,
// kalender, jabatan, mutasi pegawai & peserta didik, kenaikan kelas/kelulusan, toko, BK, surat, dan
// penilaian Kurikulum Merdeka (TP, formatif, kokurikuler, ekstrakurikuler).
import type { Row } from "../../core/types";
import * as F from "../faker";
import { FOUNDATION, UNITS, unitInfo } from "../units";
import type { SeedCtx, UnitSeed } from "./ctx";
import { makeEmployee } from "./helpers";

const ROMAN = ["I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X", "XI", "XII"];

export function seedFoundation(ctx: SeedCtx, units: UnitSeed[]): void {
	const { rng, add, rows, at, on, past, sma, inScope } = ctx;
	const unitSeed = (id: string) => units.find((u) => u.unitId === id) as UnitSeed;

	// ------------------------------------------------------------------ staf tambahan SMA (sub-peran staf)
	inScope("unit-sma", () => {
		makeEmployee(ctx, { name: "Dadang Sudrajat", gender: "L", position: "Staf Sarana Prasarana", role: "FACILITY" });
		makeEmployee(ctx, { name: "Ns. Lina Marlina, S.Kep.", gender: "P", position: "Petugas UKS", role: "HEALTH_OFFICER" });
		makeEmployee(ctx, { name: "Hj. Tati Rohayati", gender: "P", position: "Pengelola Koperasi Siswa", role: "STORE_MANAGER" });
	});
	const ROLE_BY_POSITION: [RegExp, string][] = [
		[/^Pustakawan/, "LIBRARIAN"],
		[/^Operator Dapodik/, "OPERATOR"],
		[/^Laboran/, "FACILITY"],
		[/^Musyrif/, "MUSYRIF"],
	];
	for (const e of rows("mod_employees")) {
		const role = ROLE_BY_POSITION.find(([re]) => re.test(String(e.position)))?.[1];
		if (!role) continue;
		const u = rows("core_users").find((x) => x.person_id === e.person_id);
		if (u && u.role_code === "STAFF") u.role_code = role;
	}

	// ------------------------------------------------------------------ nomor induk yayasan (NIY) & lembaga
	const firstYear = new Map<string, number>();
	const note = (personId: unknown, date: unknown) => {
		if (!personId) return;
		const y = Number(String(date ?? "2026").slice(0, 4)) || 2026;
		const id = String(personId);
		firstYear.set(id, Math.min(firstYear.get(id) ?? 9999, y));
	};
	for (const e of rows("mod_employees")) note(e.person_id, e.sk_issued_at ?? "2020-07-01");
	for (const s of rows("mod_students")) note(s.person_id, s.enrolled_on);
	for (const u of rows("core_users")) if (u.person_id && !firstYear.has(String(u.person_id))) note(u.person_id, "2024-07-01");
	const niy = new Map<string, string>();
	const ordered = [...firstYear.entries()].sort((a, b) => a[1] - b[1] || a[0].localeCompare(b[0]));
	const seqByYear: Record<number, number> = {};
	for (const [personId, year] of ordered) {
		seqByYear[year] = (seqByYear[year] ?? 0) + 1;
		niy.set(personId, `${FOUNDATION.code}-${year}-${String(seqByYear[year]).padStart(5, "0")}`);
	}
	for (const p of rows("core_persons")) {
		const number = niy.get(p.id);
		if (number) p.foundation_number = number;
	}
	// Dua orang sengaja belum bernomor: tampil sebagai "perlu diterbitkan" di halaman penomoran.
	for (const p of rows("core_persons").filter((x) => x.foundation_number).slice(-2)) p.foundation_number = null;
	const empSeq: Record<string, number> = {};
	for (const e of [...rows("mod_employees")].sort((a, b) => String(a.sk_issued_at ?? "2099").localeCompare(String(b.sk_issued_at ?? "2099")))) {
		const unit = unitInfo(String(e.scope_id));
		if (!unit) continue;
		empSeq[unit.id] = (empSeq[unit.id] ?? 0) + 1;
		const year = String(e.sk_issued_at ?? "2026").slice(0, 4);
		e.member_number = e.status === "PENDING_SK" ? null : `${unit.code}.${year}.${String(empSeq[unit.id]).padStart(3, "0")}`;
	}

	// ------------------------------------------------------------------ penugasan akun (switch lembaga)
	const CENTRAL: Record<string, string> = { FOUNDATION_ADMIN: "Admin Yayasan", FINANCE: "Keuangan Yayasan (semua lembaga)", TREASURER: "Bendahara Yayasan", HR: "SDM Yayasan", HUMAS: "Humas Yayasan" };
	const homeroomOf = new Map<string, string>();
	for (const g of rows("edu_study_groups")) if (g.homeroom_employee_id) homeroomOf.set(String(g.homeroom_employee_id), String(g.name));
	const employeesByPerson = new Map<string, Row[]>();
	for (const e of rows("mod_employees")) {
		const key = String(e.person_id);
		employeesByPerson.set(key, [...(employeesByPerson.get(key) ?? []), e]);
	}
	const studentsByPerson = new Map<string, Row[]>();
	for (const s of rows("mod_students")) {
		const key = String(s.person_id);
		studentsByPerson.set(key, [...(studentsByPerson.get(key) ?? []), s]);
	}
	const childrenByGuardian = new Map<string, Row[]>();
	const studentById = new Map(rows("mod_students").map((s) => [s.id, s]));
	for (const g of rows("core_guardianships")) {
		const child = studentById.get(String(g.student_id));
		if (!child) continue;
		const key = String(g.guardian_person_id);
		childrenByGuardian.set(key, [...(childrenByGuardian.get(key) ?? []), child]);
	}
	const member = (userId: string, scopeType: string, unitId: string | null, role: string, label: string, number: string | null, primary = false, active = true, starts: string | null = null) =>
		add("core_context_memberships", { user_id: userId, scope_type: scopeType, unit_id: unitId, role_code: role, is_active: active, member_number: number, position_label: label, starts_on: starts, ends_on: active ? null : on(-30), is_primary: primary });
	for (const u of [...rows("core_users")]) {
		const role = String(u.role_code);
		if (CENTRAL[role]) {
			member(u.id, "FOUNDATION", null, role, CENTRAL[role] as string, niy.get(String(u.person_id)) ?? null, true, true, "2020-07-01");
			continue;
		}
		if (role === "INSTITUTION_ADMIN" && u.id === sma.staffUsers.INSTITUTION_ADMIN?.id) {
			member(u.id, "INSTITUTION", "unit-sma", role, "Admin SMA (operator utama)", null, true, true, "2019-07-01");
			member(u.id, "INSTITUTION", "unit-smp", role, "Admin SMP (rangkap)", null, false, true, "2024-07-01");
			continue;
		}
		if (role === "CASHIER" && u.id === sma.staffUsers.CASHIER?.id) {
			member(u.id, "INSTITUTION", "unit-sma", "CASHIER", "Kasir Koperasi Siswa", null, true, true, "2023-07-01");
			continue;
		}
		const person = String(u.person_id ?? "");
		if (role === "STUDENT") {
			const enrolments = studentsByPerson.get(person) ?? [];
			const primary = enrolments.find((s) => s.status === "ACTIVE") ?? enrolments[0];
			for (const s of enrolments) member(u.id, "STUDENT", String(s.scope_id), "STUDENT", `${unitInfo(String(s.scope_id))?.short ?? ""} · ${String(s.grade ?? "")}`, String(s.nis ?? ""), s === primary, s.status === "ACTIVE" || s.status === "ON_LEAVE", String(s.enrolled_on ?? ""));
			if (enrolments.some((s) => s.status === "ACTIVE")) u.status = "ACTIVE";
			continue;
		}
		if (role === "GUARDIAN") {
			const seen = new Set<string>();
			for (const child of childrenByGuardian.get(person) ?? []) {
				const unit = String(child.scope_id);
				if (seen.has(unit)) continue;
				seen.add(unit);
				member(u.id, "GUARDIAN", unit, "GUARDIAN", `Wali di ${unitInfo(unit)?.short ?? unit}`, null, seen.size === 1);
			}
			continue;
		}
		const jobs = employeesByPerson.get(person) ?? [];
		if (!jobs.length) {
			member(u.id, "INSTITUTION", "unit-sma", role, "Staf (belum terhubung ke data pegawai)", null, true, u.status !== "DISABLED");
			continue;
		}
		jobs.forEach((e, i) => {
			const homeroom = homeroomOf.get(e.id);
			const category = unitInfo(String(e.scope_id))?.category;
			const suffix = !homeroom || category === "NON_FORMAL" ? "" : category === "HIGHER_ED" ? ` · Dosen PA ${homeroom}` : ` · Wali kelas ${homeroom}`;
			const label = `${String(e.position)}${suffix}`;
			member(u.id, "INSTITUTION", String(e.scope_id), i === 0 ? role : jobs.length > 1 ? "TEACHER" : role, label, String(e.member_number ?? ""), i === 0, e.status === "ACTIVE" || e.status === "PENDING_SK", String(e.sk_issued_at ?? "").slice(0, 10) || null);
		});
	}
	// Admin Lembaga pondok/STAI/LKP hanya bertugas di lembaganya (dibuat oleh generator unit: peran INSTITUTION_ADMIN).

	// ------------------------------------------------------------------ format penomoran
	const fmt = (scope: string, subject: string, pattern: string, reset: string, next: number, description: string) => inScope(scope, () => add("core_number_formats", { subject, pattern, reset_period: reset, padding: pattern.match(/SEQ:(\d)/)?.[1] ? Number(pattern.match(/SEQ:(\d)/)?.[1]) : 4, next_value: next, description }));
	fmt(FOUNDATION.id, "FOUNDATION_PERSON", "YPAH-{TAHUN_MASUK}-{SEQ:5}", "YEARLY", (seqByYear[2026] ?? 0) + 1, "Nomor induk yayasan (NIY) — satu orang satu nomor seumur hidup di yayasan; tetap saat pindah lembaga.");
	for (const u of UNITS) {
		const studentPattern = u.category === "HIGHER_ED" ? "{YY}{KODE_PRODI}{SEQ:4}" : u.category === "PESANTREN" || u.category === "DINIYAH" ? "{TAHUN_HIJRIAH}.{SEQ:4}" : u.category === "NON_FORMAL" ? "LKP-{TAHUN}-{SEQ:4}" : "{TAHUN_MASUK}{SEQ:4}";
		fmt(u.id, "STUDENT", studentPattern, "YEARLY", rng.int(40, 120), `Nomor induk ${u.category === "HIGHER_ED" ? "mahasiswa (NIM)" : u.category === "PESANTREN" || u.category === "DINIYAH" ? "santri" : u.category === "NON_FORMAL" ? "peserta kursus" : "siswa (NIS)"} ${u.name}.`);
		fmt(u.id, "EMPLOYEE", `${u.code}.{TAHUN_MASUK}.{SEQ:3}`, "NEVER", (empSeq[u.id] ?? 0) + 1, `Nomor induk pegawai di ${u.name}.`);
		fmt(u.id, "LETTER", `{SEQ:3}/{KLASIFIKASI}/${u.code}/{BULAN_ROMAWI}/{TAHUN}`, "YEARLY", rng.int(40, 90), "Nomor surat keluar (Permendikbud 5/2015-ish: urut/klasifikasi/lembaga/bulan/tahun).");
		fmt(u.id, "TRANSFER", `MUT/${u.code}/{TAHUN}/{SEQ:3}`, "YEARLY", 6, "Nomor surat keterangan pindah/mutasi.");
		if (u.category === "NON_FORMAL" || u.category === "PESANTREN" || u.category === "DINIYAH") fmt(u.id, "CERTIFICATE", u.category === "PESANTREN" ? "SYH/PPAH/{TAHUN_HIJRIAH}/{SEQ:4}" : u.category === "DINIYAH" ? `SYH/${u.code}/{TAHUN_HIJRIAH}/{SEQ:4}` : `${u.code}/{PROGRAM}/{TAHUN}/{SEQ:4}`, "YEARLY", rng.int(10, 60), u.category === "PESANTREN" ? "Nomor syahadah tahfidz." : u.category === "DINIYAH" ? "Nomor syahadah diniyah." : "Nomor sertifikat kursus.");
	}

	// ------------------------------------------------------------------ tahun ajaran & semester
	for (const u of UNITS) {
		inScope(u.id, () => {
			const periods = rows("edu_academic_periods").filter((p) => p.scope_id === u.id);
			const years = new Map<string, Row>();
			for (const p of periods) {
				const m = /(\d{4})\/(\d{4})/.exec(String(p.name));
				const yearName = m ? `${m[1]}/${m[2]}` : "2026";
				let year = years.get(yearName);
				if (!year) {
					const start = m ? `${m[1]}-07-01` : "2026-01-01";
					const end = m ? `${m[2]}-06-30` : "2026-12-31";
					year = add("edu_academic_years", { name: yearName, starts_on: start, ends_on: end, status: yearName === "2026/2027" || yearName === "2026" ? "ACTIVE" : "ARCHIVED" });
					years.set(yearName, year);
				}
				p.academic_year_id = year.id;
				p.semester = /Genap/.test(String(p.name)) ? "GENAP" : "GANJIL";
			}
			if (u.category !== "NON_FORMAL") {
				const next = add("edu_academic_years", { name: "2027/2028", starts_on: "2027-07-01", ends_on: "2028-06-30", status: "PLANNED" });
				add("edu_academic_periods", { name: u.category === "HIGHER_ED" ? "Semester Genap 2026/2027" : "2026/2027 Genap", starts_on: u.category === "HIGHER_ED" ? "2027-02-15" : "2027-01-04", ends_on: u.category === "HIGHER_ED" ? "2027-07-15" : "2027-06-19", is_active: false, academic_year_id: years.get("2026/2027")?.id ?? null, semester: "GENAP" });
				void next;
			}
		});
	}

	// ------------------------------------------------------------------ mapel, penugasan mengajar, jam, ruang, kalender
	const ELECTIVE = /Lanjut|Jepang|Peminatan/;
	for (const u of UNITS.filter((x) => x.category === "FORMAL" || x.category === "PESANTREN" || x.category === "DINIYAH")) {
		inScope(u.id, () => {
			const schedules = rows("edu_schedules").filter((s) => s.scope_id === u.id);
			const groupCount = new Set(schedules.map((s) => s.study_group_id)).size || 1;
			const minutes = new Map<string, number>();
			for (const s of schedules) minutes.set(String(s.subject), (minutes.get(String(s.subject)) ?? 0) + Number(s.ends_minute) - Number(s.starts_minute));
			for (const c of rows("grd_components").filter((x) => x.scope_id === u.id)) if (!minutes.has(String(c.subject))) minutes.set(String(c.subject), 90 * groupCount);
			const subjectId = new Map<string, string>();
			[...minutes.entries()].forEach(([name, total], i) => {
				const category = u.category === "PESANTREN" || u.category === "DINIYAH" ? (/\(/.test(name) ? "KITAB" : "DINIYAH") : ELECTIVE.test(name) ? "PILIHAN" : name === "Bahasa Sunda" ? "MULOK" : "UMUM";
				const code = name.replace(/\(.*\)/, "").trim().split(/\s+/).map((w) => w[0]).join("").toUpperCase().slice(0, 4) + String(i + 1).padStart(2, "0");
				const row = add("edu_subjects", { code, name, category, weekly_hours: Math.max(1, Math.round(total / groupCount / 45)), kktp_default: u.category === "PESANTREN" || u.category === "DINIYAH" ? 60 : 75, report_order: i + 1, levels: u.id === "unit-sma" ? "X, XI, XII" : u.id === "unit-smp" ? "VII, VIII, IX" : "Ula, Wustha, Ulya", status: "ACTIVE" });
				subjectId.set(name, row.id);
			});
			add("edu_subjects", { code: "KKA99", name: "Koding dan Kecerdasan Artifisial", category: "PILIHAN", weekly_hours: 2, kktp_default: 75, report_order: 99, levels: u.id === "unit-sma" ? "X, XI, XII" : "VII, VIII, IX", status: u.category === "FORMAL" ? "ACTIVE" : "INACTIVE" });
			for (const s of schedules) s.subject_id = subjectId.get(String(s.subject)) ?? null;
			const assign = new Map<string, { employee: unknown; subject: string; group: unknown; minutes: number; period: unknown; schedules: Row[] }>();
			for (const s of schedules) {
				s.schedule_mode = s.schedule_mode ?? "EVERY_WEEK";
				s.cycle_length = s.cycle_length ?? 1;
				s.active_weeks = s.active_weeks ?? [1];
				s.specific_dates = s.specific_dates ?? [];
				const key = `${String(s.employee_id)}|${String(s.subject)}|${String(s.study_group_id)}`;
				const a = assign.get(key) ?? { employee: s.employee_id, subject: String(s.subject), group: s.study_group_id, minutes: 0, period: s.period_id, schedules: [] };
				a.minutes += Number(s.ends_minute) - Number(s.starts_minute);
				a.schedules.push(s);
				assign.set(key, a);
			}
			let sk = 0;
			for (const a of assign.values()) {
				sk++;
				const row = add("edu_teaching_assignments", { period_id: a.period, employee_id: a.employee, subject_id: subjectId.get(a.subject), study_group_id: a.group, weekly_hours: Math.max(1, Math.round(a.minutes / 45)), sk_number: `SK.${u.code}/${String(sk).padStart(3, "0")}/VII/2026`, group_label: null, status: "ACTIVE" });
				for (const s of a.schedules) s.assignment_id = row.id;
			}
			// Contoh Kasus 1 (1 mapel 2 guru dengan pembagian siswa, rapor tetap 1 kelas) & Kasus 2 (2 mapel bergantian pekan).
			const unitGroups = rows("edu_study_groups").filter((g) => g.scope_id === u.id && g.group_type === "PRIMARY_HOMEROOM");
			const unitEmployees = rows("mod_employees").filter((e) => e.scope_id === u.id && e.status === "ACTIVE" && /Guru|Ustadz/.test(String(e.position)));
			if (u.id === "unit-sma" && unitGroups.length > 0 && unitEmployees.length >= 2) {
				const targetGroup = unitGroups[0] as Row;
				const baseSched = schedules.find((s) => s.study_group_id === targetGroup.id && s.subject !== "Matematika");
				if (baseSched) {
					const empA = baseSched.employee_id;
					const empB = unitEmployees.find((e) => e.id !== empA && !schedules.some((x) => x.employee_id === e.id && Number(x.day_of_week) === Number(baseSched.day_of_week) && Number(x.starts_minute) < Number(baseSched.ends_minute) && Number(x.ends_minute) > Number(baseSched.starts_minute)))?.id;
					const subjId = subjectId.get(String(baseSched.subject));
					const assignA = rows("edu_teaching_assignments").find((a) => a.study_group_id === targetGroup.id && a.subject_id === subjId && a.employee_id === empA);
					const groupStudents = rows("mod_students").filter((st) => st.study_group_id === targetGroup.id && st.status === "ACTIVE");
					if (empB && subjId && assignA && groupStudents.length >= 4) {
						assignA.group_label = "Kelompok A";
						const assignB = add("edu_teaching_assignments", { period_id: targetGroup.period_id, employee_id: empB, subject_id: subjId, study_group_id: targetGroup.id, weekly_hours: assignA.weekly_hours, sk_number: `SK.${u.code}/${String(++sk).padStart(3, "0")}/VII/2026`, group_label: "Kelompok B", status: "ACTIVE" });
						const half = Math.ceil(groupStudents.length / 2);
						groupStudents.slice(0, half).forEach((st) => add("edu_teaching_group_members", { assignment_id: assignA.id, student_id: st.id }));
						groupStudents.slice(half).forEach((st) => add("edu_teaching_group_members", { assignment_id: assignB.id, student_id: st.id }));
						add("edu_schedules", { period_id: targetGroup.period_id, study_group_id: targetGroup.id, subject: baseSched.subject, employee_id: empB, assignment_id: assignB.id, day_of_week: baseSched.day_of_week, starts_minute: baseSched.starts_minute, ends_minute: baseSched.ends_minute, room: "R.Kelompok B", schedule_mode: "EVERY_WEEK", cycle_length: 1, active_weeks: [1], specific_dates: [] });
					}
				}
			}
			if (u.id === "unit-madin" && unitGroups.length > 0 && unitEmployees.length >= 2) {
				const targetGroup = unitGroups[0] as Row;
				const subTranslation = add("edu_subjects", { code: "TRN91", name: "Translation", category: "DINIYAH", weekly_hours: 1, kktp_default: 60, report_order: 91, levels: "Ula, Wustha, Ulya", status: "ACTIVE" });
				const subTarjamah = add("edu_subjects", { code: "TRJ92", name: "Tarjamah", category: "DINIYAH", weekly_hours: 1, kktp_default: 60, report_order: 92, levels: "Ula, Wustha, Ulya", status: "ACTIVE" });
				const [g1, g2] = unitEmployees;
				const a1 = add("edu_teaching_assignments", { period_id: targetGroup.period_id, employee_id: g1.id, subject_id: subTranslation.id, study_group_id: targetGroup.id, weekly_hours: 1, sk_number: `SK.${u.code}/${String(++sk).padStart(3, "0")}/VII/2026`, group_label: null, status: "ACTIVE" });
				const a2 = add("edu_teaching_assignments", { period_id: targetGroup.period_id, employee_id: g2.id, subject_id: subTarjamah.id, study_group_id: targetGroup.id, weekly_hours: 1, sk_number: `SK.${u.code}/${String(++sk).padStart(3, "0")}/VII/2026`, group_label: null, status: "ACTIVE" });
				add("edu_schedules", { period_id: targetGroup.period_id, study_group_id: targetGroup.id, subject: "Translation", employee_id: g1.id, assignment_id: a1.id, day_of_week: 5, starts_minute: 945, ends_minute: 1020, room: "R. Bahasa 1", schedule_mode: "CYCLE", cycle_length: 2, active_weeks: [1], cycle_anchor_date: "2026-07-13", specific_dates: [], week_label: "Minggu Translation (Pekan 1)" });
				add("edu_schedules", { period_id: targetGroup.period_id, study_group_id: targetGroup.id, subject: "Tarjamah", employee_id: g2.id, assignment_id: a2.id, day_of_week: 5, starts_minute: 945, ends_minute: 1020, room: "R. Bahasa 1", schedule_mode: "CYCLE", cycle_length: 2, active_weeks: [2], cycle_anchor_date: "2026-07-13", specific_dates: [], week_label: "Minggu Tarjamah (Pekan 2)" });
			}
			if (u.category === "FORMAL") {
				const slots: [string, string, number, number, string][] = [
					["Apel & tadarus", "REGULER", 405, 420, "UPACARA"],
					["Jam ke-1", "REGULER", 420, 465, "PELAJARAN"],
					["Jam ke-2", "REGULER", 465, 510, "PELAJARAN"],
					["Jam ke-3", "REGULER", 510, 555, "PELAJARAN"],
					["Jam ke-4", "REGULER", 555, 600, "PELAJARAN"],
					["Istirahat 1", "REGULER", 600, 615, "ISTIRAHAT"],
					["Jam ke-5", "REGULER", 615, 660, "PELAJARAN"],
					["Jam ke-6", "REGULER", 660, 705, "PELAJARAN"],
					["Dzuhur berjamaah & makan siang", "REGULER", 705, 750, "SHOLAT"],
					["Jam ke-7", "REGULER", 750, 795, "PELAJARAN"],
					["Jam ke-8", "REGULER", 795, 840, "PELAJARAN"],
					["Jam ke-1", "JUMAT", 420, 460, "PELAJARAN"],
					["Jam ke-2", "JUMAT", 460, 500, "PELAJARAN"],
					["Jam ke-3", "JUMAT", 500, 540, "PELAJARAN"],
					["Istirahat", "JUMAT", 540, 555, "ISTIRAHAT"],
					["Jam ke-4", "JUMAT", 555, 595, "PELAJARAN"],
					["Persiapan Jumatan", "JUMAT", 660, 720, "SHOLAT"],
				];
				slots.forEach(([label, group, start, end, kind], i) => add("edu_time_slots", { sequence: i + 1, label, day_group: group, starts_minute: start, ends_minute: end, kind }));
			} else if (u.category === "DINIYAH") {
				const slots: [string, number, number, string][] = [
					["Diniyah sesi 1 (ba'da Ashar)", 945, 1020, "PELAJARAN"],
					["Istirahat", 1020, 1035, "ISTIRAHAT"],
					["Diniyah sesi 2 (ba'da Isya)", 1185, 1260, "PELAJARAN"],
				];
				slots.forEach(([label, start, end, kind], i) => add("edu_time_slots", { sequence: i + 1, label, day_group: "REGULER", starts_minute: start, ends_minute: end, kind }));
			} else {
				const slots: [string, number, number, string][] = [
					["Halaqah tahfidz ba'da Subuh", 285, 360, "NGAJI"],
					["Sekolah formal (SMA/SMP)", 420, 840, "PELAJARAN"],
					["Diniyah sesi 1 (ba'da Ashar)", 945, 1020, "NGAJI"],
					["Maghrib berjamaah & muraja'ah", 1065, 1140, "SHOLAT"],
					["Diniyah sesi 2 (ba'da Isya)", 1185, 1260, "NGAJI"],
				];
				slots.forEach(([label, start, end, kind], i) => add("edu_time_slots", { sequence: i + 1, label, day_group: "REGULER", starts_minute: start, ends_minute: end, kind }));
			}
		});
	}
	const ROOMS: Record<string, [string, string, string, number][]> = {
		"unit-sma": [["R101", "Ruang X-1", "KELAS", 36], ["R102", "Ruang X-2", "KELAS", 36], ["R201", "Ruang XI IPA 1", "KELAS", 36], ["R202", "Ruang XI IPS 1", "KELAS", 36], ["R301", "Ruang XII IPA 1", "KELAS", 36], ["LKOM", "Lab Komputer", "LAB", 32], ["LIPA", "Lab IPA", "LAB", 32], ["AULA", "Aula Al-Hikmah", "AULA", 300], ["PERP", "Perpustakaan", "PERPUSTAKAAN", 60]],
		"unit-smp": [["R101", "Ruang VII-A", "KELAS", 32], ["R102", "Ruang VII-B", "KELAS", 32], ["R201", "Ruang VIII-A", "KELAS", 32], ["R301", "Ruang IX-A", "KELAS", 32], ["LIPA", "Lab IPA Terpadu", "LAB", 32], ["LPGN", "Lapangan Olahraga", "LAPANGAN", 200]],
		"unit-ponpes": [["MSJ", "Masjid Jami' Al-Hikmah", "MASJID", 600], ["AF03", "Al-Fatih Kamar 3", "KAMAR", 8]],
		"unit-pdf": [["PDF1", "Kelas PDF Ula", "KELAS", 30], ["PDF2", "Kelas PDF Wustha", "KELAS", 30], ["PDF3", "Kelas PDF Ulya", "KELAS", 30], ["PDFA", "Aula Diniyah Formal", "AULA", 120]],
		"unit-spm": [["SPM1", "Kelas SPM Ula", "KELAS", 30], ["SPM2", "Kelas SPM Wustha", "KELAS", 30], ["SPM3", "Kelas SPM Ulya", "KELAS", 30], ["SPMA", "Aula Mu'adalah", "AULA", 120]],
		"unit-madin": [["MD1", "Kelas MDT Ula", "KELAS", 30], ["MD2", "Kelas MDT Wustha", "KELAS", 30], ["MD3", "Kelas MDT Ulya", "KELAS", 30], ["MDA", "Aula Madrasah Diniyah", "AULA", 120]],
		"unit-stai": [["T101", "Ruang T.101", "KELAS", 40], ["T102", "Ruang T.102", "KELAS", 40], ["T201", "Ruang T.201", "KELAS", 40], ["E103", "Ruang E.103", "KELAS", 40], ["MICR", "Lab Microteaching", "LAB", 24]],
		"unit-lkp": [["LK1", "Lab Komputer 1", "LAB", 16], ["LK2", "Lab Komputer 2", "LAB", 16], ["STD", "Studio Desain", "LAB", 12], ["RBH", "Ruang Bahasa", "KELAS", 16]],
	};
	for (const [unitId, list] of Object.entries(ROOMS)) inScope(unitId, () => list.forEach(([code, name, kind, capacity], i) => add("edu_rooms", { code, name, kind, capacity, building: kind === "KAMAR" ? "Asrama Al-Fatih" : `Gedung ${["A", "B"][i % 2]}`, status: i === 2 && unitId === "unit-sma" ? "MAINTENANCE" : "ACTIVE" })));
	const CALENDAR: [string, string, string, string, string, boolean][] = [
		["MPLS peserta didik baru", "MPLS", "2026-07-13", "2026-07-15", "SISWA", true],
		["Hari pertama semester ganjil", "KEGIATAN", "2026-07-13", "2026-07-13", "SEMUA", true],
		["Peringatan HUT RI ke-81", "KEGIATAN", "2026-08-17", "2026-08-17", "SEMUA", false],
		["Asesmen Sumatif Tengah Semester", "UJIAN", "2026-09-21", "2026-09-26", "SISWA", true],
		["Maulid Nabi Muhammad SAW", "LIBUR", "2026-08-26", "2026-08-26", "SEMUA", false],
		["Rapat dewan guru: evaluasi tengah semester", "RAPAT", "2026-10-03", "2026-10-03", "GURU", true],
		["Asesmen Sumatif Akhir Semester (SAS)", "UJIAN", "2026-11-30", "2026-12-05", "SISWA", true],
		["Remedial & pengayaan", "KEGIATAN", "2026-12-07", "2026-12-12", "SISWA", true],
		["Rapat pleno kenaikan & rapor", "RAPAT", "2026-12-15", "2026-12-15", "GURU", true],
		["Pembagian rapor semester ganjil", "RAPOR", "2026-12-19", "2026-12-19", "WALI", true],
		["Libur semester ganjil", "LIBUR", "2026-12-21", "2027-01-02", "SEMUA", false],
		["Hari Natal", "LIBUR", "2026-12-25", "2026-12-25", "SEMUA", false],
		["Isra Mi'raj Nabi Muhammad SAW (1448 H)", "LIBUR", "2027-01-05", "2027-01-05", "SEMUA", false],
	];
	for (const u of UNITS.filter((x) => x.category === "FORMAL")) inScope(u.id, () => CALENDAR.forEach(([title, kind, start, end, audience, effective]) => add("edu_calendar_events", { title, kind, starts_on: start, ends_on: end, audience, is_effective_day: effective, note: null })));
	inScope("unit-ponpes", () => {
		const events: [string, string, string, string][] = [
			["Haflah tasmi' & syahadah tahfidz", "KEGIATAN", "2026-12-20", "2026-12-20"],
			["Libur pondok (santri pulang)", "LIBUR", "2026-12-22", "2027-01-03"],
			["Peringatan Isra Mi'raj 1448 H", "KEGIATAN", "2027-01-05", "2027-01-05"],
			["Kunjungan wali (sambang) rutin", "KEGIATAN", "2026-12-13", "2026-12-13"],
		];
		for (const [title, kind, start, end] of events) add("edu_calendar_events", { title, kind, starts_on: start, ends_on: end, audience: "SEMUA", is_effective_day: kind !== "LIBUR", note: "Tanggal hijriah mengikuti rukyat/hisab pondok." });
	});
	for (const unitId of ["unit-pdf", "unit-spm", "unit-madin"]) inScope(unitId, () => {
		const events: [string, string, string, string][] = [
			["Imtihan Nisfu Sanah (ujian tengah tahun diniyah)", "UJIAN", "2026-12-12", "2026-12-17"],
			["Pembagian rapor diniyah", "RAPOR", "2026-12-19", "2026-12-19"],
			["Libur semester diniyah", "LIBUR", "2026-12-21", "2027-01-02"],
			["Penerimaan santri diniyah baru", "KEGIATAN", "2027-01-04", "2027-01-09"],
		];
		for (const [title, kind, start, end] of events) add("edu_calendar_events", { title, kind, starts_on: start, ends_on: end, audience: "SEMUA", is_effective_day: kind !== "LIBUR", note: null });
	});
	inScope("unit-stai", () => {
		const events: [string, string, string, string, string][] = [
			["Pengisian KRS & perwalian", "KEGIATAN", "2026-08-17", "2026-08-29", "SISWA"],
			["Perkuliahan semester ganjil", "KEGIATAN", "2026-09-01", "2026-12-23", "SEMUA"],
			["Ujian Tengah Semester (UTS)", "UJIAN", "2026-10-26", "2026-10-31", "SISWA"],
			["Ujian Akhir Semester (UAS)", "UJIAN", "2027-01-04", "2027-01-15", "SISWA"],
			["Batas input nilai dosen", "RAPAT", "2027-01-22", "2027-01-22", "GURU"],
			["Wisuda Sarjana ke-11", "KEGIATAN", "2026-10-17", "2026-10-17", "SEMUA"],
		];
		for (const [title, kind, start, end, audience] of events) add("edu_calendar_events", { title, kind, starts_on: start, ends_on: end, audience, is_effective_day: kind !== "LIBUR", note: null });
	});

	// ------------------------------------------------------------------ jabatan & penugasan jabatan
	const position = (scope: string, name: string, kind: string, level: string, jp: number, description: string) => inScope(scope, () => add("hr_positions", { name, kind, level, equivalent_hours: jp, description, status: "ACTIVE" }));
	const assignPos = (employee: Row | undefined, pos: Row, sk: string, starts: string) => {
		if (!employee) return;
		inScope(String(employee.scope_id), () => add("hr_position_assignments", { employee_id: employee.id, position_id: pos.id, sk_number: sk, starts_on: starts, ends_on: null, status: "ACTIVE" }));
	};
	position(FOUNDATION.id, "Ketua Yayasan", "STRUKTURAL", "YAYASAN", 0, "Penanggung jawab penyelenggaraan seluruh lembaga.");
	position(FOUNDATION.id, "Sekretaris Yayasan", "STRUKTURAL", "YAYASAN", 0, "Administrasi dan persuratan yayasan.");
	position(FOUNDATION.id, "Bendahara Yayasan", "STRUKTURAL", "YAYASAN", 0, "Pengelolaan keuangan terpusat semua lembaga.");
	const empIn = (unit: string, re: RegExp) => rows("mod_employees").find((e) => e.scope_id === unit && re.test(String(e.position)));
	for (const u of UNITS) {
		const head = position(u.id, u.category === "PESANTREN" ? "Mudir / Pengasuh Pondok" : u.category === "DINIYAH" ? (u.diniyahType === "SPM" ? "Mudir Mu'adalah" : "Kepala Madrasah Diniyah") : u.category === "HIGHER_ED" ? "Ketua STAI" : u.category === "NON_FORMAL" ? "Direktur LKP" : "Kepala Sekolah", "STRUKTURAL", "LEMBAGA", u.category === "FORMAL" ? 18 : 0, "Pimpinan lembaga.");
		assignPos(empIn(u.id, /^(Kepala Sekolah|Mudir|Kepala Madrasah|Ketua STAI|Direktur)/), head, `SK.${FOUNDATION.code}/${rng.digits(3)}/2024`, "2024-07-01");
		if (u.category === "FORMAL") {
			const wk = position(u.id, "Wakasek Kurikulum", "TUGAS_TAMBAHAN", "LEMBAGA", 12, "Menyusun KOSP, jadwal, penugasan, dan penilaian.");
			const ws = position(u.id, "Wakasek Kesiswaan", "TUGAS_TAMBAHAN", "LEMBAGA", 12, "Kedisiplinan, OSIS, ekstrakurikuler.");
			position(u.id, "Wakasek Sarana Prasarana", "TUGAS_TAMBAHAN", "LEMBAGA", 12, "Aset, ruang, dan pemeliharaan.");
			const wali = position(u.id, "Wali Kelas", "TUGAS_TAMBAHAN", "LEMBAGA", 2, "Pembinaan rombel, rapor, dan komunikasi wali murid.");
			const kbk = position(u.id, "Koordinator BK", "TUGAS_TAMBAHAN", "LEMBAGA", 0, "Mengoordinasikan program dan layanan BK.");
			const ktu = position(u.id, "Kepala Tata Usaha", "STRUKTURAL", "LEMBAGA", 0, "Administrasi, persuratan, dan data.");
			position(u.id, "Kepala Perpustakaan", "TUGAS_TAMBAHAN", "LEMBAGA", 12, "Pengelolaan perpustakaan sekolah.");
			position(u.id, "Pembina OSIS", "TUGAS_TAMBAHAN", "LEMBAGA", 0, "Pendampingan organisasi siswa.");
			assignPos(empIn(u.id, /Wakasek Kurikulum/), wk, `SK.${u.code}/014/VII/2026`, "2026-07-13");
			assignPos(empIn(u.id, /Wakasek Kesiswaan/), ws, `SK.${u.code}/015/VII/2026`, "2026-07-13");
			assignPos(empIn(u.id, /Guru BK/), kbk, `SK.${u.code}/016/VII/2026`, "2026-07-13");
			assignPos(empIn(u.id, /Kepala Tata Usaha/), ktu, `SK.${u.code}/017/VII/2026`, "2025-07-14");
			for (const g of rows("edu_study_groups").filter((x) => x.scope_id === u.id && x.homeroom_employee_id && x.group_type === "PRIMARY_HOMEROOM")) assignPos(rows("mod_employees").find((e) => e.id === g.homeroom_employee_id), wali, `SK.${u.code}/0${rng.int(20, 60)}/VII/2026`, "2026-07-13");
		}
		if (u.category === "PESANTREN") {
			assignPos(empIn(u.id, /Sekretaris Pondok/), position(u.id, "Sekretaris Pondok", "STRUKTURAL", "LEMBAGA", 0, "Administrasi santri dan persuratan."), "SK.PPAH/003/1447", "2025-07-01");
			assignPos(empIn(u.id, /Bagian Keamanan/), position(u.id, "Bagian Keamanan & Ketertiban", "STRUKTURAL", "LEMBAGA", 0, "Tata tertib, perizinan, dan takzir."), "SK.PPAH/011/1448", "2026-07-11");
			const kt = position(u.id, "Koordinator Tahfidz", "TUGAS_TAMBAHAN", "LEMBAGA", 0, "Target hafalan, halaqah, dan ujian tahfidz.");
			assignPos(empIn(u.id, /Muhaffizh/), kt, "SK.PPAH/012/1448", "2026-07-11");
			position(u.id, "Musyrif / Pembina Asrama", "FUNGSIONAL", "LEMBAGA", 0, "Pengasuhan santri di asrama.");
		}
		if (u.category === "DINIYAH") {
			assignPos(empIn(u.id, /Sekretaris Madrasah/), position(u.id, "Sekretaris Madrasah", "STRUKTURAL", "LEMBAGA", 0, "Administrasi santri diniyah dan persuratan."), `SK.${u.code}/003/1448`, "2026-07-11");
			const wali = position(u.id, "Wali Kelas Diniyah", "TUGAS_TAMBAHAN", "LEMBAGA", 2, "Pembinaan kelas, imtihan, dan komunikasi wali santri.");
			for (const g of rows("edu_study_groups").filter((x) => x.scope_id === u.id && x.homeroom_employee_id && x.group_type === "PRIMARY_HOMEROOM")) assignPos(rows("mod_employees").find((e) => e.id === g.homeroom_employee_id), wali, `SK.${u.code}/0${rng.int(20, 60)}/1448`, "2026-07-11");
		}
		if (u.category === "HIGHER_ED") {
			const kaprodi = position(u.id, "Ketua Program Studi", "TUGAS_TAMBAHAN", "LEMBAGA", 0, "Pengelolaan prodi, kurikulum OBE, dan akreditasi.");
			for (const p of rows("pt_study_programs").filter((x) => x.scope_id === u.id && x.head_employee_id)) assignPos(rows("mod_employees").find((e) => e.id === p.head_employee_id), kaprodi, `SK.STAIAH/0${rng.int(10, 40)}/2025`, "2025-09-01");
			const pa = position(u.id, "Dosen Pembimbing Akademik", "TUGAS_TAMBAHAN", "LEMBAGA", 0, "Perwalian KRS dan pendampingan studi.");
			assignPos(unitSeed("unit-stai").teacherRow, pa, "SK.STAIAH/052/2025", "2025-09-01");
			position(u.id, "Kepala BAAK", "STRUKTURAL", "LEMBAGA", 0, "Administrasi akademik dan kemahasiswaan.");
			position(u.id, "Kepala LPM", "STRUKTURAL", "LEMBAGA", 0, "Penjaminan mutu internal (SPMI).");
		}
		if (u.category === "NON_FORMAL") position(u.id, "Kepala Program Kursus", "TUGAS_TAMBAHAN", "LEMBAGA", 0, "Kurikulum kursus dan uji kompetensi.");
	}

	// ------------------------------------------------------------------ mutasi pegawai
	const smpTeacher = rows("mod_employees").find((e) => e.scope_id === "unit-smp" && /Guru IPA/.test(String(e.position)));
	const madinUstadz = rows("mod_employees").find((e) => e.scope_id === "unit-madin" && /Ustadz Bahasa Arab/.test(String(e.position)));
	const transfersHr: [Row | undefined, string, string, string, string, string, string][] = [
		[smpTeacher, "TUGAS_TAMBAHAN", "unit-smp", "unit-sma", "Guru Biologi (tambahan 6 JP)", "DONE", "Kekurangan guru Biologi kelas XI"],
		[madinUstadz, "TUGAS_TAMBAHAN", "unit-madin", "unit-stai", "Dosen Bahasa Arab (LB)", "SUBMITTED", "Prodi PAI membutuhkan pengampu Bahasa Arab II"],
		[sma.extraTeachers[2], "MUTASI", "unit-sma", "unit-smp", "Guru PJOK", "APPROVED", "Pemerataan beban mengajar tahun ajaran 2027/2028"],
		[sma.extraTeachers[4], "MUTASI", "unit-sma", "unit-lkp", "Instruktur Komputer", "REJECTED", "Ditolak: beban mengajar SMA belum terpenuhi (24 JP)"],
	];
	for (const [emp, kind, from, to, label, status, reason] of transfersHr) {
		if (!emp) continue;
		inScope(from, () => add("hr_transfers", { employee_id: emp.id, kind, from_unit_id: from, to_unit_id: to, position_label: label, sk_number: status === "DONE" || status === "APPROVED" ? `SK.${FOUNDATION.code}/${rng.digits(3)}/2026` : null, effective_on: status === "DONE" ? "2026-07-13" : "2027-07-12", reason, status }));
	}

	// ------------------------------------------------------------------ mutasi & pindah lembaga peserta didik
	let mutSeq = 0;
	const transfer = (scope: string, values: Record<string, unknown>) => {
		mutSeq++;
		return inScope(scope, () => add("stu_transfers", { transfer_number: `MUT/${unitInfo(scope)?.code ?? "YPAH"}/2026/${String(mutSeq).padStart(3, "0")}`, ...values }));
	};
	// Lulusan SMP 2026 yang kini siswa SMA (orang & NIY sama; NIS baru) — termasuk Rizky.
	const smaX = sma.activeStudents.filter((s) => String(s.grade).startsWith("X-"));
	const continued = [sma.me, ...smaX.filter((s) => s.id !== sma.me.id).slice(0, 3)];
	for (const s of continued) {
		const smpRow = inScope("unit-smp", () => add("mod_students", { nik: s.nik, full_name: s.full_name, birth_date: s.birth_date, grade: "IX", status: "GRADUATED", person_id: s.person_id, nisn: s.nisn, nis: `2023${rng.digits(4)}`, gender: s.gender, birth_place: s.birth_place, religion: s.religion, address: s.address, study_group_id: null, enrolled_on: "2023-07-17" }));
		transfer("unit-smp", { student_id: smpRow.id, kind: "INTERNAL", from_unit_id: "unit-smp", to_unit_id: "unit-sma", to_group_id: s.study_group_id, school_name: null, reason: "Melanjutkan ke SMA Al-Hikmah setelah lulus SMP (jalur internal yayasan)", effective_on: "2026-07-13", new_member_number: s.nis, document_key: "mutasi/skl-smp.pdf", status: "DONE" });
		const smaUser = rows("core_users").find((u) => u.person_id === s.person_id && u.role_code === "STUDENT");
		if (smaUser) member(smaUser.id, "STUDENT", "unit-smp", "STUDENT", "SMP · alumni 2026", String(smpRow.nis), false, false, "2023-07-17");
	}
	const smpGrads = (unitSeed("unit-smp").extra?.graduates as Row[] | undefined) ?? [];
	const pendingStatuses = ["SUBMITTED", "APPROVED", "APPROVED", "REJECTED", "CANCELLED"];
	smpGrads.slice(0, 5).forEach((g, i) => transfer("unit-smp", { student_id: g.id, kind: "INTERNAL", from_unit_id: "unit-smp", to_unit_id: i === 2 ? "unit-ponpes" : "unit-sma", to_group_id: null, school_name: null, reason: i === 2 ? "Melanjutkan sebagai santri mukim (program tahfidz)" : "Daftar ulang ke SMA Al-Hikmah gelombang susulan", effective_on: "2027-01-04", new_member_number: null, document_key: "mutasi/skl-smp.pdf", status: pendingStatuses[i] }));
	const staiFromSma = rows("mod_students").filter((m) => m.scope_id === "unit-stai" && sma.students.some((s) => s.status === "GRADUATED" && s.person_id === m.person_id));
	for (const m of staiFromSma) {
		const smaRow = sma.students.find((s) => s.person_id === m.person_id) as Row;
		transfer("unit-sma", { student_id: smaRow.id, kind: "INTERNAL", from_unit_id: "unit-sma", to_unit_id: "unit-stai", to_group_id: m.study_group_id, school_name: null, reason: "Lulus SMA, diterima PMB STAI jalur prestasi internal", effective_on: "2026-09-01", new_member_number: m.nis, document_key: "mutasi/ijazah-sma.pdf", status: "DONE" });
	}
	for (const s of sma.students.filter((x) => x.status === "TRANSFERRED_OUT")) transfer("unit-sma", { student_id: s.id, kind: "OUT", from_unit_id: "unit-sma", to_unit_id: null, to_group_id: null, school_name: rng.pick(["SMA Negeri 5 Bandung", "MA Persis Pajagalan", "SMA Muhammadiyah 1 Jakarta"]), reason: "Mengikuti orang tua pindah tugas", effective_on: on(-rng.int(20, 120)), new_member_number: null, document_key: "mutasi/surat-pindah.pdf", status: "DONE" });
	const outPending = sma.activeStudents.find((s) => String(s.grade).startsWith("XI ") && s.id !== sma.sibling.id) as Row;
	transfer("unit-sma", { student_id: outPending.id, kind: "OUT", from_unit_id: "unit-sma", to_unit_id: null, to_group_id: null, school_name: "SMA Negeri 2 Surabaya", reason: "Orang tua pindah domisili ke Surabaya", effective_on: on(12), new_member_number: null, document_key: null, status: "SUBMITTED" });
	const inStudent = sma.activeStudents.find((s) => String(s.grade).startsWith("XI IPS")) as Row;
	transfer("unit-sma", { student_id: inStudent.id, kind: "IN", from_unit_id: null, to_unit_id: "unit-sma", to_group_id: inStudent.study_group_id, school_name: "SMA Negeri 1 Garut", reason: "Mutasi masuk mengikuti orang tua", effective_on: "2026-08-03", new_member_number: inStudent.nis, document_key: "mutasi/surat-pindah-asal.pdf", status: "DONE" });

	// ------------------------------------------------------------------ kenaikan kelas & kelulusan
	const smaPeriods = rows("edu_academic_periods").filter((p) => p.scope_id === "unit-sma");
	const prevGenap = smaPeriods.find((p) => p.name === "2025/2026 Genap") as Row;
	const scoreOf = new Map<string, number[]>();
	for (const s of rows("grd_scores")) if (s.status === "FINAL") scoreOf.set(String(s.student_id), [...(scoreOf.get(String(s.student_id)) ?? []), Number(s.score)]);
	const attendanceOf = new Map<string, [number, number]>();
	for (const a of rows("mod_attendance")) {
		if (a.person_type !== "STUDENT") continue;
		const cur = attendanceOf.get(String(a.person_id)) ?? [0, 0];
		cur[1]++;
		if (a.status === "PRESENT" || a.status === "LATE") cur[0]++;
		attendanceOf.set(String(a.person_id), cur);
	}
	const stats = (s: Row) => {
		const scores = scoreOf.get(s.id) ?? [];
		const avg = scores.length ? Math.round((scores.reduce((a, b) => a + b, 0) / scores.length) * 10) / 10 : null;
		const below = scores.filter((x) => x < 75).length;
		const [present, total] = attendanceOf.get(s.id) ?? [0, 0];
		const pct = total ? Math.round((present / total) * 1000) / 10 : null;
		return { avg, below, pct };
	};
	const nextName = (group: string) => group.replace(/^XI /, "XII ").replace(/^X-(\d)/, "XI $1").replace(/^XI (\d)$/, "XI IPA $1");
	inScope("unit-sma", () => {
		const applied = add("edu_promotion_batches", { name: "Kenaikan kelas 2025/2026", kind: "KENAIKAN", period_from_id: prevGenap.id, academic_year_to: "2026/2027", meeting_on: "2026-06-15", minutes_number: "BA.SMAAH/021/VI/2026", decided_by: String(sma.principal.full_name), status: "APPLIED", note: "Rapat pleno dewan guru; 2 peserta didik tidak naik." });
		for (const [i, s] of sma.activeStudents.filter((x) => !String(x.grade).startsWith("X-")).entries()) {
			const st = stats(s);
			add("edu_promotion_items", { batch_id: applied.id, student_id: s.id, from_group_id: null, to_group_name: String(s.grade), average_score: st.avg, attendance_pct: st.pct, below_kktp_count: st.below, recommendation: "NAIK", decision: "NAIK", reason: null, certificate_number: null });
			void i;
		}
		for (const s of sma.activeStudents.filter((x) => String(x.grade).startsWith("X-")).slice(4, 6)) add("edu_promotion_items", { batch_id: applied.id, student_id: s.id, from_group_id: s.study_group_id, to_group_name: String(s.grade), average_score: 66.4, attendance_pct: 81.5, below_kktp_count: 6, recommendation: "TINGGAL", decision: "TINGGAL", reason: "Kehadiran di bawah 85% dan 6 mapel belum mencapai KKTP setelah remedial.", certificate_number: null });
		const grad = add("edu_promotion_batches", { name: "Kelulusan 2025/2026", kind: "KELULUSAN", period_from_id: prevGenap.id, academic_year_to: "2026/2027", meeting_on: "2026-05-30", minutes_number: "BA.SMAAH/019/V/2026", decided_by: String(sma.principal.full_name), status: "APPLIED", note: "Kriteria kelulusan satuan pendidikan (menyelesaikan seluruh program & sikap baik)." });
		sma.students.filter((x) => x.status === "GRADUATED").forEach((s, i) => add("edu_promotion_items", { batch_id: grad.id, student_id: s.id, from_group_id: null, to_group_name: "Alumni 2026", average_score: 80 + rng.int(0, 12), attendance_pct: 93 + rng.int(0, 6), below_kktp_count: 0, recommendation: "LULUS", decision: "LULUS", reason: null, certificate_number: `SKL/SMAAH/2026/${String(i + 1).padStart(3, "0")}` }));
		const active = rows("edu_academic_periods").find((p) => p.scope_id === "unit-sma" && p.is_active) as Row;
		const draft = add("edu_promotion_batches", { name: "Kenaikan kelas 2026/2027", kind: "KENAIKAN", period_from_id: active.id, academic_year_to: "2027/2028", meeting_on: null, minutes_number: null, decided_by: null, status: "DRAFT", note: "Simulasi dari nilai semester berjalan; keputusan final memakai rapor semester genap." });
		for (const s of sma.activeStudents.filter((x) => !String(x.grade).startsWith("XII"))) {
			const st = stats(s);
			const rec = (st.avg ?? 80) < 70 || st.below > 4 || (st.pct ?? 100) < 85 ? "TINGGAL" : "NAIK";
			const homeroomDone = s.study_group_id === sma.homeroomGroup.id && s.id !== sma.me.id && rng.chance(0.5);
			add("edu_promotion_items", { batch_id: draft.id, student_id: s.id, from_group_id: s.study_group_id, to_group_name: nextName(String(s.grade)), average_score: st.avg, attendance_pct: st.pct, below_kktp_count: st.below, recommendation: rec, decision: homeroomDone ? rec : "PENDING", reason: homeroomDone && rec === "TINGGAL" ? "Usulan wali kelas: kehadiran & ketuntasan belum memenuhi." : null, certificate_number: null });
		}
		const lulus = add("edu_promotion_batches", { name: "Kelulusan 2026/2027", kind: "KELULUSAN", period_from_id: active.id, academic_year_to: "2027/2028", meeting_on: null, minutes_number: null, decided_by: null, status: "DRAFT", note: "Dibuka setelah asesmen sumatif akhir jenjang." });
		for (const s of sma.activeStudents.filter((x) => String(x.grade).startsWith("XII"))) {
			const st = stats(s);
			add("edu_promotion_items", { batch_id: lulus.id, student_id: s.id, from_group_id: s.study_group_id, to_group_name: "Alumni 2027", average_score: st.avg, attendance_pct: st.pct, below_kktp_count: st.below, recommendation: "LULUS", decision: "PENDING", reason: null, certificate_number: null });
		}
	});
	inScope("unit-smp", () => {
		const smpGenap = rows("edu_academic_periods").find((p) => p.scope_id === "unit-smp" && p.name === "2025/2026 Genap") as Row;
		const b = add("edu_promotion_batches", { name: "Kelulusan 2025/2026", kind: "KELULUSAN", period_from_id: smpGenap.id, academic_year_to: "2026/2027", meeting_on: "2026-06-02", minutes_number: "BA.SMPAH/011/VI/2026", decided_by: "Hj. Euis Komariah, M.Pd.", status: "APPLIED", note: null });
		rows("mod_students").filter((s) => s.scope_id === "unit-smp" && s.status === "GRADUATED").forEach((s, i) => add("edu_promotion_items", { batch_id: b.id, student_id: s.id, from_group_id: null, to_group_name: "Alumni 2026", average_score: 78 + rng.int(0, 14), attendance_pct: 92 + rng.int(0, 7), below_kktp_count: 0, recommendation: "LULUS", decision: "LULUS", reason: null, certificate_number: `SKL/SMPAH/2026/${String(i + 1).padStart(3, "0")}` }));
		add("edu_promotion_batches", { name: "Kenaikan kelas 2025/2026", kind: "KENAIKAN", period_from_id: smpGenap.id, academic_year_to: "2026/2027", meeting_on: "2026-06-12", minutes_number: "BA.SMPAH/014/VI/2026", decided_by: "Hj. Euis Komariah, M.Pd.", status: "APPLIED", note: "Semua peserta didik naik kelas." });
	});
	inScope("unit-madin", () => {
		const prev = rows("edu_academic_periods").find((p) => p.scope_id === "unit-madin" && !p.is_active) as Row;
		add("edu_promotion_batches", { name: "Kenaikan jenjang diniyah 1447 H", kind: "KENAIKAN", period_from_id: prev.id, academic_year_to: "2026/2027", meeting_on: "2026-06-18", minutes_number: "BA.MDTAH/007/1447", decided_by: "Ust. Ahmad Syarifuddin, M.Pd.I.", status: "APPLIED", note: "Kenaikan jenjang berdasarkan imtihan akhir sanah dan hafalan nadzom." });
	});

	// ------------------------------------------------------------------ toko & koperasi
	const outlets: Record<string, Row> = {};
	inScope("unit-sma", () => {
		outlets.kop = add("pos_outlets", { name: "Koperasi Siswa SMA", kind: "KOPERASI", location: "Gedung A lantai 1", manager_employee_id: rows("mod_employees").find((e) => /Pengelola Koperasi/.test(String(e.position)))?.id ?? null, opening_hours: "06.30–15.00", status: "OPEN" });
		outlets.kantin = add("pos_outlets", { name: "Kantin Sehat SMA", kind: "KANTIN", location: "Samping lapangan", manager_employee_id: null, opening_hours: "06.30–14.00", status: "OPEN" });
	});
	inScope("unit-ponpes", () => {
		outlets.kp = add("pos_outlets", { name: "Kantin Pondok", kind: "KANTIN", location: "Dekat Asrama Al-Fatih", manager_employee_id: null, opening_hours: "05.30–21.30", status: "OPEN" });
		outlets.kitab = add("pos_outlets", { name: "Toko Kitab Al-Hikmah", kind: "TOKO_KITAB", location: "Serambi masjid", manager_employee_id: rows("mod_employees").find((e) => /Toko Kitab/.test(String(e.position)))?.id ?? null, opening_hours: "07.00–17.00 (Jumat tutup)", status: "OPEN" });
	});
	// SMP & STAI: outlet tanpa shift berjalan (kasir membuka shift sendiri); LKP belum punya toko.
	inScope("unit-smp", () => {
		outlets.smp = add("pos_outlets", { name: "Kantin & Koperasi SMP", kind: "KANTIN", location: "Selasar gedung SMP", manager_employee_id: null, opening_hours: "06.45–13.30", status: "OPEN" });
	});
	inScope("unit-stai", () => {
		outlets.stai = add("pos_outlets", { name: "Koperasi Mahasiswa STAI", kind: "KOPERASI", location: "Gedung rektorat lantai dasar", manager_employee_id: null, opening_hours: "08.00–16.00", status: "OPEN" });
	});
	const categories = inScope(FOUNDATION.id, () => ["Alat tulis", "Seragam & atribut", "Makanan", "Minuman", "Kitab & buku", "Kebutuhan santri"].map((name) => add("pos_categories", { name, description: null })));
	const cat = (name: string) => (categories.find((c) => c.name === name) as Row).id;
	const PRODUCTS: [string, string, string, string, number, number, number][] = [
		["kop", "Alat tulis", "Buku tulis 38 lembar", "PCS", 3_500_00, 5_000_00, 140],
		["kop", "Alat tulis", "Pulpen hitam 0,5", "PCS", 2_000_00, 3_000_00, 220],
		["kop", "Alat tulis", "Pensil 2B", "PCS", 2_500_00, 3_500_00, 4],
		["kop", "Alat tulis", "Kertas HVS A4 (rim)", "PAK", 52_000_00, 60_000_00, 12],
		["kop", "Seragam & atribut", "Dasi SMA", "PCS", 12_000_00, 18_000_00, 35],
		["kop", "Seragam & atribut", "Badge lokasi Al-Hikmah", "PCS", 4_000_00, 7_000_00, 2],
		["kop", "Seragam & atribut", "Kaos olahraga", "PCS", 65_000_00, 85_000_00, 24],
		["kantin", "Makanan", "Nasi box ayam", "PCS", 11_000_00, 15_000_00, 40],
		["kantin", "Makanan", "Roti isi cokelat", "PCS", 3_000_00, 5_000_00, 60],
		["kantin", "Minuman", "Air mineral 600 ml", "BOTOL", 2_500_00, 4_000_00, 96],
		["kantin", "Minuman", "Susu kotak 200 ml", "PCS", 4_000_00, 6_000_00, 3],
		["kp", "Makanan", "Mie goreng porsi", "PCS", 6_000_00, 9_000_00, 50],
		["kp", "Minuman", "Teh manis hangat", "PCS", 1_500_00, 3_000_00, 120],
		["kp", "Kebutuhan santri", "Sabun mandi", "PCS", 3_000_00, 4_500_00, 48],
		["kp", "Kebutuhan santri", "Deterjen sachet", "PCS", 1_000_00, 2_000_00, 6],
		["kp", "Kebutuhan santri", "Sarung tenun", "PCS", 85_000_00, 115_000_00, 9],
		["kitab", "Kitab & buku", "Kitab Fathul Qarib (makna pegon)", "EKS", 28_000_00, 38_000_00, 22],
		["kitab", "Kitab & buku", "Kitab Al-Jurumiyah", "EKS", 9_000_00, 14_000_00, 30],
		["kitab", "Kitab & buku", "Mushaf Al-Qur'an hafalan 15 baris", "EKS", 75_000_00, 95_000_00, 4],
		["kitab", "Kitab & buku", "Buku setoran tahfidz", "PCS", 6_000_00, 10_000_00, 70],
		["kitab", "Kebutuhan santri", "Peci hitam", "PCS", 22_000_00, 30_000_00, 18],
		["smp", "Makanan", "Nasi kuning porsi", "PCS", 7_000_00, 10_000_00, 35],
		["smp", "Minuman", "Air mineral 600 ml", "BOTOL", 2_500_00, 4_000_00, 80],
		["smp", "Alat tulis", "Buku tulis 38 lembar", "PCS", 3_500_00, 5_000_00, 60],
		["smp", "Seragam & atribut", "Dasi SMP", "PCS", 11_000_00, 16_000_00, 5],
		["stai", "Kitab & buku", "Buku Metodologi Studi Islam", "EKS", 55_000_00, 72_000_00, 14],
		["stai", "Alat tulis", "Map skripsi & sampul", "PCS", 4_000_00, 6_500_00, 120],
		["stai", "Seragam & atribut", "Jas almamater STAI", "PCS", 140_000_00, 175_000_00, 3],
		["stai", "Minuman", "Kopi sachet seduh", "PCS", 2_000_00, 4_000_00, 90],
	];
	const products: Row[] = [];
	PRODUCTS.forEach(([o, c, name, unit, cost, price, stock], i) => {
		const outlet = outlets[o] as Row;
		products.push(inScope(String(outlet.scope_id), () => add("pos_products", { outlet_id: outlet.id, category_id: cat(c), sku: `PRD-${String(i + 1).padStart(4, "0")}`, barcode: `899${rng.digits(10)}`, name, unit, cost_minor: cost, price_minor: price, stock_qty: stock, min_stock: c === "Kitab & buku" ? 5 : 10, is_consignment: o === "kantin" && c === "Makanan", status: i === 6 ? "INACTIVE" : "ACTIVE" })));
	});
	const suppliers = inScope(FOUNDATION.id, () => [
		add("pos_suppliers", { name: "CV Sinar Dunia Stationery", kind: "DISTRIBUTOR", contact_name: "Pak Herman", phone: F.phone(rng), address: "Jl. Soekarno-Hatta, Bandung", status: "ACTIVE" }),
		add("pos_suppliers", { name: "Konveksi Berkah Jaya", kind: "PRODUSEN", contact_name: "Bu Neneng", phone: F.phone(rng), address: "Cigondewah, Bandung", status: "ACTIVE" }),
		add("pos_suppliers", { name: "Catering Bu Siti (titipan)", kind: "KONSINYASI", contact_name: "Bu Siti", phone: F.phone(rng), address: "Cibiru", status: "ACTIVE" }),
		add("pos_suppliers", { name: "Penerbit Kitab Toha Putra", kind: "DISTRIBUTOR", contact_name: "Ust. Arif", phone: F.phone(rng), address: "Semarang", status: "ACTIVE" }),
		add("pos_suppliers", { name: "Toko Grosir Amanah", kind: "DISTRIBUTOR", contact_name: "H. Ujang", phone: F.phone(rng), address: "Pasar Ujungberung", status: "INACTIVE" }),
	]);
	const purchaseStatus = ["RECEIVED", "RECEIVED", "ORDERED", "DRAFT", "CANCELLED", "RECEIVED", "ORDERED", "RECEIVED"];
	purchaseStatus.forEach((status, i) => {
		const outlet = [outlets.kop, outlets.kitab, outlets.kp, outlets.kop, outlets.kantin, outlets.kitab, outlets.kp, outlets.kop][i] as Row;
		const outletProducts = products.filter((p) => p.outlet_id === outlet.id);
		inScope(String(outlet.scope_id), () => {
			const po = add("pos_purchases", { purchase_number: `PO/2026/${String(i + 1).padStart(4, "0")}`, outlet_id: outlet.id, supplier_id: (suppliers[[0, 3, 4, 1, 2, 3, 4, 0][i] as number] as Row).id, ordered_on: on(-30 + i * 3), received_on: status === "RECEIVED" ? on(-27 + i * 3) : null, total_minor: 0, payment_status: status === "RECEIVED" ? (i % 2 ? "UNPAID" : "PAID") : "UNPAID", status, note: status === "CANCELLED" ? "Harga naik; dibatalkan." : null });
			let total = 0;
			for (const p of rng.sample(outletProducts, Math.min(3, outletProducts.length))) {
				const qty = rng.int(10, 60);
				total += qty * Number(p.cost_minor);
				add("pos_purchase_items", { purchase_id: po.id, product_id: p.id, quantity: qty, cost_minor: p.cost_minor });
				if (status === "RECEIVED") add("pos_stock_moves", { product_id: p.id, moved_at: at(-27 + i * 3, 10), kind: "PEMBELIAN", quantity: qty, reference: po.purchase_number, note: null });
			}
			po.total_minor = total;
		});
	});
	for (const p of rng.sample(products, 6)) inScope(String(p.scope_id), () => add("pos_stock_moves", { product_id: p.id, moved_at: at(-rng.int(1, 20), 16), kind: rng.pick(["OPNAME", "RUSAK", "RETUR"]), quantity: -rng.int(1, 4), reference: "Stok opname mingguan", note: rng.pick(["Selisih hitung fisik", "Kemasan rusak", "Kedaluwarsa"]) }));
	const cashierSma = sma.staffUsers.CASHIER as Row;
	const cashierPondok = rows("core_users").find((u) => u.role_code === "CASHIER" && u.id !== cashierSma.id) as Row;
	const shifts: Row[] = [];
	for (let d = 6; d >= 0; d--) {
		for (const [outlet, cashier] of [[outlets.kop, cashierSma], [outlets.kp, cashierPondok]] as [Row, Row][]) {
			const open = d === 0;
			const sales = rng.int(40, 140) * 10_000_00;
			const opening = 200_000_00;
			const expected = opening + Math.round(sales * 0.55);
			const closing = open ? null : expected + (d === 3 && outlet === outlets.kop ? -15_000_00 : 0);
			const status = open ? "OPEN" : d <= 1 ? "CLOSED" : d === 2 ? "DEPOSITED" : "VERIFIED";
			shifts.push(inScope(String(outlet.scope_id), () => add("pos_shifts", { outlet_id: outlet.id, cashier_user_id: cashier?.id ?? cashierSma.id, opened_at: at(-d, 6, 30), closed_at: open ? null : at(-d, 15, 5), opening_cash_minor: opening, sales_total_minor: sales, expected_cash_minor: expected, closing_cash_minor: closing, difference_minor: closing === null ? null : closing - expected, deposited_minor: status === "DEPOSITED" || status === "VERIFIED" ? (closing ?? 0) - opening : null, status })));
		}
	}
	const kopProducts = products.filter((p) => p.outlet_id === outlets.kop?.id || p.outlet_id === outlets.kantin?.id);
	for (const sale of rows("mod_pos_sales").filter((s) => s.scope_id === "unit-sma")) {
		const day = Math.max(0, Math.min(6, Math.round((Date.UTC(2026, 11, 11) - new Date(String(sale.created_at)).getTime()) / 86_400_000)));
		sale.outlet_id = outlets.kop?.id;
		sale.shift_id = shifts.find((s) => s.outlet_id === outlets.kop?.id && String(s.opened_at).slice(0, 10) === on(-day))?.id ?? null;
		sale.buyer_name = rng.chance(0.6) ? String(rng.pick(sma.activeStudents).full_name) : null;
		for (const item of rows("mod_pos_sale_items").filter((x) => x.sale_id === sale.id)) item.product_id = (rng.pick(kopProducts) as Row).id;
	}
	inScope("unit-ponpes", () => {
		const pondokProducts = products.filter((p) => p.scope_id === "unit-ponpes");
		for (let i = 0; i < 24; i++) {
			const lines = rng.sample(pondokProducts, rng.int(1, 3));
			const day = Math.floor(i / 4);
			const outletId = lines[0]?.outlet_id;
			const sale = add("mod_pos_sales", { sale_number: `POS/PPAH/2026/${String(i + 1).padStart(5, "0")}`, payment_method: rng.weighted([["WALLET_CARD", 55], ["CASH", 30], ["WALLET_FINGERPRINT", 15]] as const), total_minor: 0, client_nonce: rng.uuid(), synced_at: at(-day, 20), status: i === 7 ? "VOIDED" : "COMPLETED", created_at: at(-day, rng.int(6, 20), rng.int(0, 59)), outlet_id: outletId, shift_id: shifts.find((s) => s.outlet_id === outletId && String(s.opened_at).slice(0, 10) === on(-day))?.id ?? null, buyer_name: rng.chance(0.7) ? String(rng.pick(rows("mod_students").filter((s) => s.scope_id === "unit-ponpes")).full_name) : null });
			let total = 0;
			for (const p of lines) {
				const qty = rng.int(1, 3);
				total += qty * Number(p.price_minor);
				add("mod_pos_sale_items", { sale_id: sale.id, item_id: null, quantity: qty, price_minor: p.price_minor, item_name: p.name, product_id: p.id });
			}
			sale.total_minor = total;
		}
	});

	// ------------------------------------------------------------------ BK lengkap (SMA)
	inScope("unit-sma", () => {
		const counselor = sma.counselors[0] as Row;
		const activePeriod = sma.activePeriod;
		const programs = [
			["Orientasi layanan BK kelas X", "LAYANAN_DASAR", "PRIBADI", "Peserta didik baru mengenal layanan BK dan cara meminta bantuan.", "Kelas X", 6, "DONE"],
			["Pencegahan perundungan & kekerasan seksual", "LAYANAN_DASAR", "SOSIAL", "Peserta didik mampu mengenali, menolak, dan melaporkan perundungan.", "Semua kelas", 8, "ACTIVE"],
			["Gaya & strategi belajar efektif", "LAYANAN_DASAR", "BELAJAR", "Peserta didik memahami gaya belajar dan menyusun jadwal belajar.", "Kelas X–XI", 6, "ACTIVE"],
			["Peminatan & perencanaan studi lanjut", "PEMINATAN", "KARIR", "Peserta didik kelas XII menyusun rencana studi lanjut/karier.", "Kelas XII", 10, "ACTIVE"],
			["Konseling individu & kelompok responsif", "RESPONSIF", "PRIBADI", "Membantu peserta didik yang mengalami masalah segera.", "Sesuai kebutuhan", 20, "ACTIVE"],
			["Kunjungan rumah & konferensi kasus", "RESPONSIF", "SOSIAL", "Kolaborasi dengan wali untuk kasus berat.", "Sesuai kebutuhan", 6, "ACTIVE"],
			["Pengembangan profesi konselor (MGBK)", "DUKUNGAN_SISTEM", "BELAJAR", "Konselor mengikuti MGBK dan supervisi.", "Konselor", 4, "DRAFT"],
			["Asesmen kebutuhan peserta didik (AUM & DCM)", "DUKUNGAN_SISTEM", "PRIBADI", "Pemetaan kebutuhan layanan untuk program tahunan.", "Semua kelas", 4, "DONE"],
		] as const;
		const programRows = programs.map(([name, component, field, objective, target, hours, status]) => add("bk_programs", { name, kind: "TAHUNAN", component, field, objective, target_group: target, planned_hours: hours, status, evaluation: status === "DONE" ? "Terlaksana 100%; 92% peserta didik memahami alur layanan BK." : null }));
		const methods = ["CERAMAH", "DISKUSI", "PERMAINAN", "SIMULASI", "STUDI_KASUS"];
		for (let i = 0; i < 10; i++) {
			const g = sma.groups[i % sma.groups.length] as Row;
			const done = i < 6;
			add("bk_classical_services", { program_id: (programRows[[0, 1, 2, 3, 1, 2, 3, 1, 2, 0][i] as number] as Row).id, study_group_id: g.id, held_on: on(done ? -60 + i * 9 : 3 + i * 2), topic: ["Mengenal layanan BK", "Stop perundungan: kenali & laporkan", "Menemukan gaya belajarku", "Peta jalur kuliah & beasiswa", "Etika bermedia sosial", "Manajemen waktu menjelang SAS", "Mengenal jurusan di perguruan tinggi", "Membangun pertemanan sehat", "Mengelola stres ujian", "Adaptasi lingkungan sekolah baru"][i], method: methods[i % methods.length], counselor_employee_id: (sma.counselors[i % 2] as Row).id, evaluation_process: done ? "Peserta aktif bertanya; 3 kelompok presentasi." : null, evaluation_result: done ? `${rng.int(78, 96)}% peserta mencapai tujuan layanan (angket refleksi).` : null, status: done ? "DONE" : "PLANNED" });
		}
		const cases = rows("bk_cases").filter((c) => c.scope_id === "unit-sma");
		const kinds = ["INDIVIDU", "INDIVIDU", "KELOMPOK", "KONSULTASI", "MEDIASI", "KONFERENSI_KASUS"];
		const fields = ["BELAJAR", "PRIBADI", "SOSIAL", "KARIR"];
		rows("bk_sessions").filter((s) => s.scope_id === "unit-sma").forEach((s, i) => {
			s.kind = kinds[i % kinds.length];
			s.field = s.student_id === sma.me.id ? "BELAJAR" : fields[i % fields.length];
			s.topic = s.student_id === sma.me.id ? "Pendampingan belajar Matematika & manajemen waktu" : rng.pick(["Konflik dengan teman sekelas", "Motivasi belajar menurun", "Rencana studi lanjut", "Adaptasi di asrama", "Hubungan dengan orang tua"]);
			s.case_id = cases.find((c) => c.student_id === s.student_id)?.id ?? null;
			s.follow_up = s.status === "DONE" ? "Pantau 2 pekan; koordinasi dengan wali kelas." : null;
		});
		const highCase = cases.find((c) => c.severity === "HIGH") ?? cases[0];
		const refStatus = ["SENT", "ACCEPTED", "DONE", "DRAFT"];
		for (let i = 0; i < 4; i++) {
			const c = i === 0 ? highCase : (cases[i + 2] ?? highCase);
			if (!c) continue;
			add("bk_referrals", { case_id: c.id, student_id: c.student_id, kind: ["PSIKOLOG", "PUSKESMAS", "UPTD_PPA", "PSIKOLOG"][i], referred_to: ["Psikolog Klinik Tumbuh Kembang Bandung", "Puskesmas Cibiru (layanan PKPR)", "UPTD PPA Kota Bandung", "Biro Psikologi Universitas"][i], reason: ["Gejala kecemasan berat yang memerlukan asesmen klinis", "Pemeriksaan kesehatan reproduksi remaja", "Indikasi kekerasan dalam rumah tangga", "Tes minat bakat lanjutan"][i], referred_on: on(-rng.int(5, 40)), status: refStatus[i], result_note: i === 2 ? "Ditangani UPTD PPA; pendampingan psikologis 6 sesi." : null });
		}
		for (let i = 0; i < 12; i++) {
			const s = i < 2 ? sma.me : (rng.pick(sma.activeStudents) as Row);
			add("bk_anecdotal_notes", { student_id: s.id, observed_on: on(-rng.int(1, 50)), observer_employee_id: (i < 2 ? sma.teacher : rng.pick(sma.employees)).id, situation: rng.pick(["Pembelajaran Matematika jam ke-3", "Istirahat di kantin", "Kegiatan kelompok IPA", "Upacara Senin"]), behavior: i === 0 ? "Rizky terlihat mengantuk dan tidak mencatat; mengaku tidur larut karena muraja'ah." : rng.pick(["Menyendiri dan menolak bergabung kelompok", "Membantu teman yang kesulitan tanpa diminta", "Berselisih paham dengan teman, lalu meminta maaf", "Tidak membawa buku dua hari berturut-turut"]), interpretation: rng.chance(0.6) ? "Perlu konfirmasi lewat konseling individu." : null, follow_up: rng.chance(0.5) ? "Dirujuk ke konselor; informasikan ke wali kelas." : null });
		}
		for (let i = 0; i < 4; i++) {
			const c = cases[i] as Row | undefined;
			if (!c) continue;
			add("bk_behavior_contracts", { student_id: c.student_id, case_id: c.id, agreed_on: on(-rng.int(10, 60)), commitments: i === 0 ? "Datang sebelum 06.55, menyerahkan jadwal belajar mingguan ke konselor setiap Senin." : "Tidak mengulangi perilaku, menghormati teman, aktif di kegiatan kelas.", consequences: "Bila dilanggar: pemanggilan orang tua dan pengurangan hak kegiatan ekstrakurikuler 2 pekan.", review_on: on(rng.int(3, 30)), signed_student: true, signed_guardian: i !== 3, status: ["ACTIVE", "ACTIVE", "FULFILLED", "VIOLATED"][i] });
		}
		const reqTopics = ["BELAJAR", "PRIBADI", "SOSIAL", "KARIR", "PERUNDUNGAN", "LAINNYA"];
		const reqStatus = ["NEW", "NEW", "SCHEDULED", "DONE", "DECLINED", "SCHEDULED"];
		const myScheduled = rows("bk_sessions").find((s) => s.student_id === sma.me.id && s.status === "SCHEDULED");
		for (let i = 0; i < 10; i++) {
			const s = i === 0 ? sma.me : (rng.pick(sma.activeStudents) as Row);
			const topic = i === 0 ? "BELAJAR" : (reqTopics[i % reqTopics.length] as string);
			add("bk_requests", { student_id: s.id, requested_by: i === 1 ? "WALI" : i === 2 ? "GURU" : "SISWA", topic, description: i === 0 ? "Ingin konsultasi cara membagi waktu antara sekolah, diniyah, dan setoran tahfidz." : topic === "PERUNDUNGAN" ? "Ada teman yang sering diejek di grup kelas." : "Ingin bercerita tentang masalah yang sedang dialami.", preferred_at: at(rng.int(1, 6), rng.int(9, 13)), is_anonymous: topic === "PERUNDUNGAN", urgency: topic === "PERUNDUNGAN" ? "SEGERA" : "BIASA", session_id: i === 0 ? (myScheduled?.id ?? null) : null, status: i === 0 ? "SCHEDULED" : (reqStatus[i % reqStatus.length] as string) });
		}
		rows("bk_interest_assessments").filter((a) => a.scope_id === "unit-sma").forEach((a, i) => {
			a.instrument = ["RIASEC", "AUM Umum", "DCM", "Sosiometri", "Gaya Belajar (VAK)"][i % 5];
			a.assessed_on = on(-rng.int(5, 80));
			a.summary = ["Tipe dominan Investigatif–Sosial; cocok rumpun pendidikan & kesehatan.", "12 masalah terdeteksi; terbanyak bidang belajar (DPI).", "Butir masalah tertinggi: kesehatan & waktu luang.", "Bintang kelas: 3 siswa; 2 siswa terisolasi perlu perhatian.", "Gaya belajar dominan visual."][i % 5];
			a.status = i % 4 === 3 ? "ASSIGNED" : i % 4 === 2 ? "COMPLETED" : "ANALYZED";
		});
		void counselor;
		void activePeriod;
	});

	// ------------------------------------------------------------------ surat: templat, ajuan, surat masuk & disposisi
	const TEMPLATES: [string, string, string, string, boolean][] = [
		["Surat Keterangan Aktif Belajar", "KETERANGAN", "PP.03", "Yang bertanda tangan di bawah ini, {{jabatan_penandatangan}} {{nama_lembaga}}, menerangkan bahwa:\n\nNama: {{nama}}\nNIS/NISN: {{nomor_induk}} / {{nisn}}\nKelas: {{kelas}}\n\nadalah benar peserta didik aktif pada tahun pelajaran {{tahun_ajaran}}. Surat keterangan ini dibuat untuk keperluan {{keperluan}}.", true],
		["Surat Keterangan Lulus (SKL)", "KETERANGAN", "PP.04", "Berdasarkan hasil rapat pleno dewan guru tanggal {{tanggal_rapat}}, {{nama}} (NIS {{nomor_induk}}) dinyatakan LULUS dari {{nama_lembaga}} tahun pelajaran {{tahun_ajaran}}.", true],
		["Surat Rekomendasi Beasiswa", "REKOMENDASI", "PP.06", "Dengan ini kami merekomendasikan {{nama}}, peserta didik kelas {{kelas}}, untuk mengikuti seleksi {{keperluan}}. Yang bersangkutan berakhlak baik dan berprestasi.", true],
		["Surat Tugas", "TUGAS", "KP.05", "{{jabatan_penandatangan}} {{nama_lembaga}} menugaskan {{nama}} untuk {{keperluan}} pada tanggal {{tanggal}}.", true],
		["Undangan Rapat Wali Murid", "UNDANGAN", "HM.02", "Mengharap kehadiran Bapak/Ibu wali dari {{nama}} pada {{tanggal}} pukul 08.00 WIB di {{tempat}} dengan acara {{keperluan}}.", false],
		["Surat Panggilan Orang Tua", "PANGGILAN", "PP.09", "Sehubungan dengan {{keperluan}}, kami mengundang Bapak/Ibu wali dari {{nama}} (kelas {{kelas}}) untuk hadir di ruang BK pada {{tanggal}}.", false],
		["Surat Izin Kegiatan", "IZIN", "PP.07", "Memberikan izin kepada {{nama}} untuk mengikuti {{keperluan}} pada {{tanggal}} dengan tetap menyelesaikan tugas yang tertinggal.", true],
		["Surat Keterangan Pindah", "MUTASI", "PP.05", "Menerangkan bahwa {{nama}} (NIS {{nomor_induk}}) kelas {{kelas}} pindah ke {{tujuan}} terhitung {{tanggal}} atas permintaan orang tua/wali.", true],
		["SK Pembagian Tugas Mengajar", "KEPUTUSAN", "KP.01", "MEMUTUSKAN\nMenetapkan pembagian tugas mengajar guru tahun pelajaran {{tahun_ajaran}} sebagaimana lampiran keputusan ini.", false],
		["Edaran Libur Semester", "EDARAN", "HM.01", "Diberitahukan kepada seluruh warga {{nama_lembaga}} bahwa libur semester ganjil berlangsung {{tanggal}}. Kegiatan belajar dimulai kembali sesuai kalender akademik.", false],
	];
	const templateRows = inScope("unit-sma", () => TEMPLATES.map(([name, category, code, body, requestable]) => add("ltr_templates", { name, category, classification_code: code, body, signer_role: category === "KEPUTUSAN" ? "Kepala Sekolah" : "Kepala Sekolah", requestable, requires_approval: category !== "EDARAN", status: name === "Surat Izin Kegiatan" ? "INACTIVE" : "ACTIVE" })));
	inScope("unit-ponpes", () => add("ltr_templates", { name: "Surat Izin Pulang Santri", category: "IZIN", classification_code: "SN.02", body: "Memberikan izin pulang kepada santri {{nama}} (nomor induk {{nomor_induk}}) mulai {{tanggal}} untuk keperluan {{keperluan}}; kembali ke pondok sebelum Maghrib pada tanggal yang ditentukan.", signer_role: "Bagian Keamanan", requestable: true, requires_approval: true, status: "ACTIVE" }));
	inScope("unit-stai", () => add("ltr_templates", { name: "Surat Keterangan Masih Kuliah", category: "KETERANGAN", classification_code: "AK.01", body: "Menerangkan bahwa {{nama}} (NIM {{nomor_induk}}) adalah mahasiswa aktif Program Studi {{prodi}} semester {{semester}} tahun akademik {{tahun_ajaran}}.", signer_role: "Kepala BAAK", requestable: true, requires_approval: false, status: "ACTIVE" }));
	// Lembaga lain memakai templat yang relevan dengan jenisnya (diajukan siswa/wali tanpa datang ke TU).
	inScope("unit-smp", () => TEMPLATES.filter(([, category]) => ["KETERANGAN", "REKOMENDASI", "MUTASI", "TUGAS", "PANGGILAN"].includes(category)).map(([name, category, code, body, requestable]) => add("ltr_templates", { name, category, classification_code: code, body, signer_role: "Kepala Sekolah", requestable, requires_approval: true, status: "ACTIVE" })));
	inScope("unit-ponpes", () => add("ltr_templates", { name: "Surat Keterangan Santri Aktif", category: "KETERANGAN", classification_code: "SN.01", body: "Yang bertanda tangan di bawah ini, {{jabatan_penandatangan}} {{nama_lembaga}}, menerangkan bahwa {{nama}} (nomor induk santri {{nomor_induk}}) adalah santri mukim aktif tahun {{tahun_ajaran}}. Surat ini dibuat untuk keperluan {{keperluan}}.", signer_role: "Mudir", requestable: true, requires_approval: false, status: "ACTIVE" }));
	inScope("unit-lkp", () => add("ltr_templates", { name: "Surat Keterangan Peserta Kursus", category: "KETERANGAN", classification_code: "KR.01", body: "Menerangkan bahwa {{nama}} (nomor peserta {{nomor_induk}}) terdaftar sebagai peserta program {{program}} di {{nama_lembaga}}. Surat ini dibuat untuk keperluan {{keperluan}}.", signer_role: "Direktur", requestable: true, requires_approval: false, status: "ACTIVE" }));
	const smaLetters = rows("mod_letters").filter((l) => l.scope_id === "unit-sma");
	smaLetters.forEach((l, i) => {
		const tpl = templateRows[i % templateRows.length] as Row;
		l.template_id = tpl.id;
		l.classification_code = tpl.classification_code;
		l.letter_date = on(-i * 4);
		l.recipient = i % 3 === 0 ? "Dinas Pendidikan Provinsi Jawa Barat" : String((rng.pick(sma.activeStudents) as Row).full_name);
		if (l.status !== "DRAFT") l.letter_number = `${String(40 + i).padStart(3, "0")}/${String(tpl.classification_code)}/SMAAH/${ROMAN[11 - (i % 3)]}/2026`;
	});
	const requestStatus = ["SUBMITTED", "SUBMITTED", "PROCESSING", "APPROVED", "SIGNED", "DONE", "DONE", "REJECTED"];
	const tplBy = (name: string) => templateRows.find((t) => t.name === name) as Row;
	const requests: [string, string, Row | null, string, string, string][] = [
		["SISWA", String(sma.me.full_name), sma.me, "Surat Keterangan Aktif Belajar", "Pengajuan Program Indonesia Pintar (PIP)", "DONE"],
		["WALI", String(sma.guardianPerson.full_name), sma.sibling, "Surat Keterangan Aktif Belajar", "Persyaratan tunjangan anak di kantor ayah", "PROCESSING"],
		["SISWA", String(sma.me.full_name), sma.me, "Surat Rekomendasi Beasiswa", "Beasiswa tahfidz Baznas Kota Bandung", "SUBMITTED"],
		["GURU", String(sma.teacher.full_name), null, "Surat Tugas", "Mendampingi OSN Matematika tingkat provinsi", "SIGNED"],
	];
	let reqSeq = 0;
	inScope("unit-sma", () => {
		for (const [kind, name, student, template, purpose, status] of requests) {
			reqSeq++;
			add("ltr_requests", { request_number: `AJS/2026/${String(reqSeq).padStart(4, "0")}`, template_id: tplBy(template).id, requester_kind: kind, requester_name: name, student_id: student?.id ?? null, purpose, needed_by: on(rng.int(2, 14)), letter_id: status === "DONE" || status === "SIGNED" ? (smaLetters.find((l) => l.status === "SIGNED")?.id ?? null) : null, status, note: null, created_at: past(15, 1) });
		}
		for (let i = 0; i < 10; i++) {
			reqSeq++;
			const s = rng.pick(sma.activeStudents) as Row;
			const status = requestStatus[i % requestStatus.length] as string;
			add("ltr_requests", { request_number: `AJS/2026/${String(reqSeq).padStart(4, "0")}`, template_id: (templateRows[[0, 2, 6, 7, 0][i % 5] as number] as Row).id, requester_kind: i % 3 === 0 ? "WALI" : "SISWA", requester_name: i % 3 === 0 ? F.personName(rng, "L").name : String(s.full_name), student_id: s.id, purpose: rng.pick(["Pendaftaran lomba", "Persyaratan BPJS keluarga", "Beasiswa daerah", "Pindah domisili"]), needed_by: on(rng.int(-5, 20)), letter_id: null, status, note: status === "REJECTED" ? "Data kelas tidak sesuai; ajukan ulang." : null, created_at: past(30, 1) });
		}
		const natures = ["BIASA", "PENTING", "SEGERA", "BIASA", "RAHASIA"];
		const incomingStatus = ["NEW", "NEW", "DISPOSED", "DISPOSED", "DONE", "ARCHIVED"];
		const senders = ["Dinas Pendidikan Provinsi Jawa Barat", "Cabang Dinas Pendidikan Wilayah VII", "Kementerian Agama Kota Bandung", "Universitas Pendidikan Indonesia", "Puskesmas Cibiru", "Polsek Cibiru", "Komite Sekolah", "PT Telkom Indonesia (CSR)"];
		const subjects = ["Undangan sosialisasi SPMB 2027", "Pendataan Dapodik semester ganjil", "Permohonan izin penelitian mahasiswa", "Jadwal imunisasi BIAS", "Penyuluhan bahaya narkoba", "Rapat komite: rencana kegiatan semester genap", "Tawaran beasiswa CSR", "Edaran kalender pendidikan 2026/2027"];
		for (let i = 0; i < 10; i++) {
			const status = incomingStatus[i % incomingStatus.length] as string;
			const inc = add("ltr_incoming", { agenda_number: `AG-${String(120 + i).padStart(4, "0")}`, received_on: on(-i * 3), letter_number: `${rng.digits(3)}/${rng.pick(["PK.03", "TU.01", "HM.02"])}/${rng.pick(["Disdik", "Cadisdik", "Kemenag"])}/2026`, letter_date: on(-i * 3 - 2), sender: senders[i % senders.length], subject: subjects[i % subjects.length], nature: natures[i % natures.length], attachment_key: "surat-masuk/scan.pdf", status });
			if (status !== "NEW") {
				const targets = rng.sample(sma.employees.filter((e) => /Wakasek|Kepala Tata Usaha|Guru BK|Operator/.test(String(e.position))), 2);
				targets.forEach((emp, j) => add("ltr_dispositions", { incoming_id: inc.id, to_employee_id: emp.id, instruction: rng.pick(["TINDAK_LANJUTI", "PELAJARI", "HADIRI", "SIAPKAN_JAWABAN", "ARSIPKAN"]), note: j === 0 ? "Koordinasikan dan laporkan hasilnya." : null, due_on: on(rng.int(-2, 10)), status: status === "DONE" || status === "ARCHIVED" ? "DONE" : j === 0 ? "READ" : "SENT", response: status === "DONE" ? "Sudah dihadiri; notula terlampir." : null }));
			}
		}
	});

	// ------------------------------------------------------------------ penilaian Kurikulum Merdeka (SMA)
	inScope("unit-sma", () => {
		const TP: Record<string, string[]> = {
			Matematika: ["Menyelesaikan masalah yang berkaitan dengan bilangan berpangkat dan bentuk akar", "Menerapkan sifat-sifat logaritma dalam penyelesaian masalah", "Menyelesaikan sistem persamaan linear tiga variabel", "Menyelesaikan masalah yang berkaitan dengan fungsi kuadrat", "Menerapkan perbandingan trigonometri pada segitiga siku-siku", "Menyajikan dan menafsirkan data statistika"],
			"Bahasa Indonesia": ["Mengevaluasi informasi dalam teks laporan hasil observasi", "Menulis teks eksposisi dengan argumen yang logis", "Menyampaikan gagasan secara lisan dalam diskusi", "Menganalisis unsur intrinsik cerpen"],
			"Bahasa Inggris": ["Understanding descriptive texts about places", "Writing personal recounts", "Giving and responding to opinions", "Comprehending announcements"],
			Fisika: ["Melakukan pengukuran dan analisis ketidakpastian", "Menganalisis gerak lurus", "Menerapkan hukum Newton", "Menganalisis energi terbarukan"],
		};
		const levelX = sma.levels[0] as Row;
		for (const [subject, list] of Object.entries(TP)) list.forEach((description, i) => add("grd_learning_objectives", { subject, grade_level_id: levelX.id, phase: "E", code: `TP ${i + 1}`, description, sequence: i + 1 }));
		for (const c of rows("grd_components").filter((x) => x.scope_id === "unit-sma")) {
			c.kind = /Akhir Semester/.test(String(c.name)) ? "SAS" : "SUMATIF_LM";
			c.objective_code = /Materi 1/.test(String(c.name)) ? "TP 1–2" : /Materi 2/.test(String(c.name)) ? "TP 3–4" : "TP 1–6";
			c.assessed_on = /Materi 1/.test(String(c.name)) ? on(-70) : /Materi 2/.test(String(c.name)) ? on(-35) : on(-8);
		}
		const members = (sma.studentsByGroup[sma.homeroomGroup.id] ?? []).filter((s) => s.status === "ACTIVE");
		for (const [i, tp] of ["TP 1", "TP 2", "TP 3", "TP 4"].entries()) {
			const comp = add("grd_components", { study_group_id: sma.homeroomGroup.id, subject: "Matematika", name: `Formatif ${tp} (kuis & observasi)`, weight_pct: 0, kktp: 75, remedial_policy: "HIGHEST", kind: "FORMATIF", objective_code: tp, assessed_on: on(-75 + i * 15) });
			for (const s of members) {
				const mark = rng.weighted([["TERCAPAI", 70], ["PERLU_BIMBINGAN", 20], ["BELUM", 10]] as const);
				add("grd_scores", { component_id: comp.id, student_id: s.id, score: mark === "TERCAPAI" ? rng.int(76, 98) : mark === "PERLU_BIMBINGAN" ? rng.int(65, 75) : rng.int(45, 64), letter: null, narrative: mark === "TERCAPAI" ? "Sudah menguasai." : "Perlu latihan tambahan dengan contoh kontekstual.", status: "FINAL", mark });
			}
		}
		const DIMENSIONS = ["PENALARAN_KRITIS", "KOLABORASI", "KEWARGAAN"];
		for (const s of sma.activeStudents) {
			const complete = s.study_group_id === sma.homeroomGroup.id;
			for (const dimension of DIMENSIONS) {
				if (!complete && rng.chance(0.5)) continue;
				const level = rng.weighted([["BSH", 55], ["SB", 20], ["MB", 20], ["BB", 5]] as const);
				add("rpt_cocurricular", { student_id: s.id, period_id: sma.activePeriod.id, theme: "Gaya Hidup Berkelanjutan: Bank Sampah Sekolah", dimension, level, note: level === "SB" ? "Memimpin kelompok dan mengajukan solusi kreatif." : level === "MB" ? "Mulai terlibat dengan pendampingan." : null });
			}
		}
		const ekskul = rows("saf_extracurriculars").filter((x) => x.scope_id === "unit-sma");
		for (const s of sma.activeStudents) {
			const pick = s.id === sma.me.id ? ekskul.filter((e) => /Pramuka|Tahfidz/.test(String(e.name))) : rng.sample(ekskul, rng.int(1, 2));
			for (const e of pick) add("rpt_extracurricular_grades", { student_id: s.id, period_id: sma.activePeriod.id, extracurricular_id: e.id, predicate: rng.weighted([["SANGAT_BAIK", 30], ["BAIK", 55], ["CUKUP", 15]] as const), note: /Pramuka/.test(String(e.name)) ? "Wajib (Pramuka) — aktif dalam latihan rutin." : null });
		}
	});
	void past;
}

