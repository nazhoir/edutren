// SMP Al-Hikmah: kelas VII–IX Kurikulum Merdeka. Ahmad Fauzi juga mengajar Matematika kelas IX di sini;
// Fajar Wijaya (anak ketiga Hendra) di VIII-A; lulusan 2026 menjadi bahan fitur pindah lembaga ke SMA.
import type { Row } from "../../core/types";
import * as F from "../faker";
import type { SeedCtx, UnitSeed } from "./ctx";
import { linkGuardian, makeEmployee, makeStudent, schoolDays } from "./helpers";

const SUBJECTS = ["Matematika", "Bahasa Indonesia", "Bahasa Inggris", "IPA", "IPS", "Pendidikan Agama Islam", "PPKn", "Informatika", "PJOK", "Seni Budaya"];
const SLOTS: [number, number][] = [
	[420, 500],
	[500, 580],
	[595, 675],
	[735, 815],
];

export function seedSmp(ctx: SeedCtx): UnitSeed {
	const { rng, add, at, on, past, sma } = ctx;
	const periods = [
		add("edu_academic_periods", { name: "2025/2026 Ganjil", starts_on: "2025-07-14", ends_on: "2025-12-20", is_active: false }),
		add("edu_academic_periods", { name: "2025/2026 Genap", starts_on: "2026-01-05", ends_on: "2026-06-20", is_active: false }),
		add("edu_academic_periods", { name: "2026/2027 Ganjil", starts_on: "2026-07-13", ends_on: "2026-12-19", is_active: true }),
	];
	const period = periods[2] as Row;
	const levels = ["VII", "VIII", "IX"].map((name, i) => add("edu_grade_levels", { name, sequence: 7 + i }));
	const curriculum = add("cur_curricula", { framework_type: "MERDEKA", name: "Kurikulum Merdeka SMP", grading_scale_config: { min: 0, max: 100, kktp: 75, bobot: { sumatif_lm: 60, sas: 40 } } });

	// ---------------------------------------------------------------- pegawai
	const employees: Row[] = [];
	const head = makeEmployee(ctx, { name: "Hj. Euis Komariah, M.Pd.", gender: "P", position: "Kepala Sekolah", domain: "smp.alhikmah.sch.id" });
	employees.push(head.employee);
	const ahmad = makeEmployee(ctx, { name: String(sma.teacher.full_name), gender: "L", position: "Guru Matematika", person: ctx.rows("core_persons").find((p) => p.id === sma.teacher.person_id), user: null, extra: { email: sma.teacher.email, phone: sma.teacher.phone, employment_type: "GTY" } });
	employees.push(ahmad.employee);
	const bySubject: Record<string, Row> = { Matematika: ahmad.employee };
	for (const subject of SUBJECTS.slice(1)) {
		const p = F.staffName(rng);
		const e = makeEmployee(ctx, { name: p.name, gender: p.gender, position: `Guru ${subject}`, domain: "smp.alhikmah.sch.id" });
		employees.push(e.employee);
		bySubject[subject] = e.employee;
	}
	const counselor = makeEmployee(ctx, { name: "Rani Oktaviani, S.Pd.", gender: "P", position: "Guru BK", domain: "smp.alhikmah.sch.id" });
	employees.push(counselor.employee);
	for (const position of ["Kepala Tata Usaha", "Staf Tata Usaha", "Operator Dapodik", "Pustakawan"]) {
		const p = F.staffName(rng);
		employees.push(makeEmployee(ctx, { name: p.name, gender: p.gender, position, domain: "smp.alhikmah.sch.id" }).employee);
	}

	// ---------------------------------------------------------------- rombel & siswa
	const groupNames: [string, number][] = [
		["VII-A", 0],
		["VII-B", 0],
		["VIII-A", 1],
		["VIII-B", 1],
		["IX-A", 2],
		["IX-B", 2],
	];
	const homeroomPool = employees.filter((e) => /^Guru (?!BK)/.test(String(e.position)) && e.id !== ahmad.employee.id);
	const groups = groupNames.map(([name, li], i) =>
		add("edu_study_groups", { period_id: period.id, grade_level_id: (levels[li] as Row).id, name, group_type: "PRIMARY_HOMEROOM", specialization_id: null, homeroom_employee_id: (homeroomPool[i % homeroomPool.length] as Row).id, quota: 32, curriculum_id: curriculum.id }),
	);
	const students: Row[] = [];
	const byGroup: Record<string, Row[]> = {};
	let seq = 0;
	const entryYear = (grade: string) => (grade.startsWith("VII-") ? 2026 : grade.startsWith("VIII") ? 2025 : 2024);
	function enroll(name: string, gender: "L" | "P", group: Row, status = "ACTIVE", person?: Row): Row {
		seq++;
		const year = entryYear(String(group.name));
		const { student } = makeStudent(ctx, { name, gender, minAge: 12, maxAge: 15, group, grade: String(group.name), status, nis: `${year}${String(seq).padStart(4, "0")}`, enrolledOn: `${year}-07-14`, domain: "siswa.smp.alhikmah.sch.id", person });
		students.push(student);
		(byGroup[group.id] ??= []).push(student);
		add("edu_study_group_memberships", { study_group_id: group.id, student_id: student.id, primary_period_id: period.id, joined_on: "2026-07-13" });
		return student;
	}
	// Fajar Wijaya: anak ketiga Hendra, VIII-A.
	const fajar = enroll("Fajar Wijaya", "L", groups[2] as Row);
	linkGuardian(ctx, fajar, sma.guardianPerson, "AYAH");
	linkGuardian(ctx, fajar, sma.mother, "IBU");
	for (const group of groups) {
		const target = 12 - (byGroup[group.id]?.length ?? 0);
		for (let i = 0; i < target; i++) {
			const p = F.personName(rng);
			const s = enroll(p.name, p.gender, group, rng.chance(0.04) ? "ON_LEAVE" : "ACTIVE");
			linkGuardian(ctx, s, undefined, rng.pick(["AYAH", "AYAH", "IBU", "WALI"]));
		}
	}
	// Lulusan SMP 2026 (kelas IX 2025/2026): sebagian melanjutkan ke SMA Al-Hikmah (lihat stu_transfers).
	const graduates: Row[] = [];
	for (let i = 0; i < 10; i++) {
		seq++;
		const p = F.personName(rng);
		const { student } = makeStudent(ctx, { name: p.name, gender: p.gender, minAge: 15, maxAge: 16, group: null, grade: "IX", status: "GRADUATED", nis: `2023${String(seq).padStart(4, "0")}`, enrolledOn: "2023-07-17", domain: "siswa.smp.alhikmah.sch.id", user: null });
		students.push(student);
		graduates.push(student);
	}
	const active = students.filter((s) => s.status === "ACTIVE");

	// ---------------------------------------------------------------- jadwal & nilai
	const schedules: Row[] = [];
	groups.forEach((group, g) => {
		for (let slot = 0; slot < 20; slot++) {
			const subject = SUBJECTS[(slot + g * 2) % SUBJECTS.length] as string;
			const [start, end] = SLOTS[slot % 4] as [number, number];
			schedules.push(add("edu_schedules", { period_id: period.id, study_group_id: group.id, subject, employee_id: (bySubject[subject] as Row).id, day_of_week: Math.floor(slot / 4) + 1, starts_minute: start, ends_minute: end, room: `R.${["VII", "VIII", "IX"].indexOf(String(group.name).split("-")[0] as string) + 1}0${(g % 2) + 1}` }));
		}
	});
	const COMPONENTS: [string, string, number, string][] = [
		["Sumatif Lingkup Materi 1", "SUMATIF_LM", 30, "TP 1–2"],
		["Sumatif Lingkup Materi 2", "SUMATIF_LM", 30, "TP 3–4"],
		["Sumatif Akhir Semester", "SAS", 40, "TP 1–6"],
	];
	for (const group of groups) {
		for (const subject of ["Matematika", "Bahasa Indonesia", "IPA", "Bahasa Inggris"]) {
			for (const [ci, [name, kind, weight, tp]] of COMPONENTS.entries()) {
				const comp = add("grd_components", { study_group_id: group.id, subject, name, weight_pct: weight, kktp: 75, remedial_policy: "HIGHEST", kind, objective_code: tp, assessed_on: on(ci === 0 ? -80 : ci === 1 ? -40 : -6) });
				if (ci === 2 && subject === "Matematika" && String(group.name).startsWith("IX")) continue;
				for (const s of byGroup[group.id] ?? []) {
					if (s.status !== "ACTIVE") continue;
					const score = 58 + rng.int(0, 40);
					add("grd_scores", { component_id: comp.id, student_id: s.id, score, letter: score >= 90 ? "A" : score >= 80 ? "B" : score >= 75 ? "C" : "D", narrative: null, status: ci === 2 ? "DRAFT" : "FINAL" });
				}
			}
		}
	}
	for (const s of active) {
		add("rpt_cards", { period_id: period.id, student_id: s.id, template_id: (sma.templates[0] as Row).id, payload: { sakit: rng.int(0, 3), izin: rng.int(0, 2), alpa: rng.int(0, 1) }, status: "DRAFT", published_at: null });
	}

	// ---------------------------------------------------------------- presensi & tagihan
	for (const s of active) {
		for (const offset of schoolDays(8)) {
			const status = rng.weighted([["PRESENT", 88], ["LATE", 4], ["PERMIT", 3], ["SICK", 3], ["ABSENT", 2]] as const);
			add("mod_attendance", { person_id: s.id, person_type: "STUDENT", attendance_date: on(offset), method: rng.pick(["QR", "RFID", "MANUAL"]), check_in: status === "PRESENT" || status === "LATE" ? at(offset, 6, status === "LATE" ? rng.int(5, 30) + 60 : rng.int(25, 59)) : at(offset, 7, 0), status, check_out: status === "PRESENT" || status === "LATE" ? at(offset, 13, rng.int(30, 59)) : null, note: null, created_at: at(offset, 7, 20) });
		}
	}
	let invSeq = 0;
	const months: [string, number][] = [
		["Oktober 2026", -70],
		["November 2026", -40],
		["Desember 2026", -10],
	];
	for (const s of active) {
		months.forEach(([label, days], mi) => {
			invSeq++;
			const status = s.id === fajar.id ? (["PAID", "PAID", "UNPAID"][mi] as string) : mi === 2 ? rng.weighted([["PAID", 30], ["UNPAID", 70]] as const) : rng.weighted([["PAID", 85], ["PARTIAL", 5], ["UNPAID", 10]] as const);
			const total = 650_000_00;
			const paid = status === "PAID" ? total : status === "PARTIAL" ? 300_000_00 : 0;
			const inv = add("mod_invoices", { invoice_number: `INV/SMP/2026/${String(invSeq).padStart(5, "0")}`, student_id: s.id, total_minor: total, paid_minor: paid, status, channel: paid ? rng.pick(["VA", "QRIS", "CASH"]) : null, voided_at: null, void_reason: null, title: `SPP ${label}`, due_on: on(days + 20), created_at: at(days, 9) });
			add("mod_invoice_ledgers", { invoice_id: inv.id, label: `SPP ${label}`, amount_minor: total });
			if (paid) add("mod_invoice_payments", { invoice_id: inv.id, amount_minor: paid, channel: inv.channel, reference: null, idempotency_key: rng.uuid(), paid_by_user_id: (sma.staffUsers.FINANCE as Row).id, paid_at: at(days + rng.int(1, 10), 10) });
		});
	}

	// ---------------------------------------------------------------- SPMB & BK
	const wave = add("ppdb_waves", { name: "SPMB SMP 2027 — Gelombang 1", track: "REGULER", opens_on: on(-10), closes_on: on(60), quota: 64, form_fee_minor: 150_000_00, status: "OPEN" });
	for (let i = 0; i < 14; i++) {
		const p = F.personName(rng);
		add("ppdb_applications", { wave_id: wave.id, registration_number: `SPMB27-SMP-${String(i + 1).padStart(4, "0")}`, nik: F.nik(rng, F.birthDate(rng, 11, 12), p.gender), full_name: p.name, birth_date: "2014-05-12", gender: p.gender, origin_school: `SD ${rng.pick(["Negeri", "IT", "Islam"])} ${rng.int(1, 60)} Bandung`, guardian_name: F.personName(rng, "L").name, guardian_phone: F.phone(rng), test_score: i < 6 ? rng.int(60, 95) : null, status: rng.pick(["SUBMITTED", "VERIFIED", "TESTED"]), note: null, created_at: past(10, 0) });
	}
	const counselorUser = ctx.rows("core_users").find((u) => u.person_id === counselor.employee.person_id) as Row;
	for (let i = 0; i < 4; i++) add("bk_cases", { student_id: (rng.pick(active) as Row).id, severity: ["LOW", "MEDIUM", "LOW", "HIGH"][i], summary: rng.pick(["Sulit fokus belajar setelah pindah rumah", "Sering terlambat karena jarak rumah jauh", "Konflik kelompok belajar"]), status: ["OPEN", "MONITORING", "CLOSED", "OPEN"][i], share_with_guardian: rng.chance(0.5), counselor_user_id: counselorUser.id });
	add("saf_student_orgs", { name: "OSIS SMP Al-Hikmah", org_type: "OSIS", period_label: "2026/2027" });
	add("core_announcements", { title: "Pembagian rapor SMP Sabtu, 19 Desember", body: "Rapor semester ganjil dibagikan wali kelas pukul 08.00–11.00; wali yang berhalangan dapat mengunduh rapor di portal.", audience: "WALI", pinned: true, published_at: at(-1, 13) });
	add("core_announcements", { title: "Asesmen sumatif akhir semester selesai", body: "Remedial dan pengayaan berlangsung 14–16 Desember sesuai jadwal dari guru mata pelajaran.", audience: "SEMUA", pinned: false, published_at: at(-4, 7) });

	return { unitId: "unit-smp", period, employees, students, groups, teacherRow: ahmad.employee, personaStudent: fajar, extra: { graduates, schedules, curriculum, levels } };
}
