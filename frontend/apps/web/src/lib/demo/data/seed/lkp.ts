// LKP Al-Hikmah Komputer: program kursus berbasis unit kompetensi (SKKNI), angkatan/gelombang, sesi &
// presensi, penilaian per unit + uji kompetensi (K/BK), sertifikat ber-QR, penyaluran kerja, evaluasi
// instruktur, dan biaya kursus (cicilan). Ahmad Fauzi mengajar kelas Microsoft Excel.
import type { Row } from "../../core/types";
import * as F from "../faker";
import type { SeedCtx, UnitSeed } from "./ctx";
import { makeEmployee, makeStudent } from "./helpers";

type ProgramSpec = [string, string, string, string, number, number, number, string, [string, string, number][]];
const PROGRAMS: ProgramSpec[] = [
	["OPK", "Operator Komputer", "KOMPUTER", "DASAR", 48, 24, 1_500_000_00, "SKKNI Bidang Operator Komputer", [["TIK.OP01.001.01", "Mengoperasikan sistem operasi", 8], ["TIK.OP01.002.01", "Mengolah dokumen dengan pengolah kata", 12], ["TIK.OP01.003.01", "Mengolah data dengan lembar kerja", 12], ["TIK.OP01.004.01", "Membuat bahan presentasi", 8], ["TIK.OP01.005.01", "Menggunakan internet dan surel", 8]]],
	["XLS", "Microsoft Excel untuk Administrasi", "KOMPUTER", "MENENGAH", 24, 12, 900_000_00, "SKKNI Bidang Administrasi Perkantoran", [["TIK.OP02.010.01", "Mengelola rumus dan fungsi", 8], ["TIK.OP02.011.01", "Menyajikan data dengan tabel pivot dan grafik", 8], ["TIK.OP02.012.01", "Mengotomasi laporan sederhana", 8]]],
	["DGR", "Desain Grafis", "DESAIN", "MENENGAH", 60, 30, 2_250_000_00, "SKKNI Bidang Desain Grafis", [["SEN.DG01.001.01", "Menerapkan prinsip desain", 12], ["SEN.DG01.002.01", "Mengolah gambar bitmap", 16], ["SEN.DG01.003.01", "Membuat ilustrasi vektor", 16], ["SEN.DG01.004.01", "Menyiapkan berkas cetak & digital", 16]]],
	["AKM", "Akuntansi Komputer", "AKUNTANSI", "MENENGAH", 48, 24, 1_750_000_00, "SKKNI Bidang Akuntansi", [["AKT.KM01.001.01", "Menyusun jurnal umum", 12], ["AKT.KM01.002.01", "Mengoperasikan aplikasi akuntansi", 18], ["AKT.KM01.003.01", "Menyusun laporan keuangan", 18]]],
	["ENG", "English Conversation", "BAHASA", "DASAR", 36, 18, 1_200_000_00, "CEFR A2", [["BHS.EN01.001.01", "Daily conversation", 12], ["BHS.EN01.002.01", "Presentation & interview", 12], ["BHS.EN01.003.01", "Business correspondence", 12]]],
];

export function seedLkp(ctx: SeedCtx): UnitSeed {
	const { rng, add, at, on, sma } = ctx;
	const periods = [
		add("edu_academic_periods", { name: "Gelombang III 2026", starts_on: "2026-07-01", ends_on: "2026-09-30", is_active: false }),
		add("edu_academic_periods", { name: "Gelombang IV 2026", starts_on: "2026-10-01", ends_on: "2026-12-31", is_active: true }),
	];
	const period = periods[1] as Row;
	add("cur_curricula", { framework_type: "SKKNI_COURSE", name: "Kurikulum Berbasis Kompetensi LKP", grading_scale_config: { kompeten_min: 70, predikat: { SANGAT_BAIK: 86, BAIK: 71, CUKUP: 56, KURANG: 0 } } });

	const employees: Row[] = [];
	const hire = (name: string, gender: "L" | "P", position: string, role?: string) => {
		const e = makeEmployee(ctx, { name, gender, position, role, domain: "lkp-alhikmah.id" });
		employees.push(e.employee);
		return e.employee;
	};
	hire("Drs. Hendi Suhendi", "L", "Direktur LKP", "PRINCIPAL");
	hire("Wulan Sari, A.Md.", "P", "Admin & Keuangan LKP", "INSTITUTION_ADMIN");
	const instructors = [hire("Rudi Hartono, S.Kom.", "L", "Instruktur Komputer", "TEACHER"), hire("Mega Pratiwi, S.Ds.", "P", "Instruktur Desain Grafis", "TEACHER"), hire("Irma Yuliani, S.E., Ak.", "P", "Instruktur Akuntansi", "TEACHER"), hire("Brian Santoso, S.S.", "L", "Instruktur Bahasa Inggris", "TEACHER")];
	const ahmad = makeEmployee(ctx, { name: String(sma.teacher.full_name), gender: "L", position: "Instruktur Microsoft Excel", person: ctx.rows("core_persons").find((p) => p.id === sma.teacher.person_id), user: null, extra: { email: sma.teacher.email, phone: sma.teacher.phone, employment_type: "HONORER" } }).employee;
	employees.push(ahmad);
	const instructorFor: Record<string, Row> = { OPK: instructors[0] as Row, XLS: ahmad, DGR: instructors[1] as Row, AKM: instructors[2] as Row, ENG: instructors[3] as Row };

	const programs: Row[] = [];
	const unitsBy: Record<string, Row[]> = {};
	for (const [code, name, field, level, hours, sessions, fee, skkni, units] of PROGRAMS) {
		const program = add("crs_programs", { code, name, field, level, duration_hours: hours, sessions_count: sessions, fee_minor: fee, skkni_ref: skkni, description: `Program ${name} ${hours} jam pelajaran, diakhiri uji kompetensi.`, status: "ACTIVE" });
		programs.push(program);
		unitsBy[program.id] = units.map(([ucode, title, uh], i) => add("crs_competency_units", { program_id: program.id, code: ucode, title, hours: uh, sequence: i + 1 }));
	}
	add("crs_programs", { code: "JHT", name: "Menjahit Busana Muslim", field: "TATA_BUSANA", level: "DASAR", duration_hours: 40, sessions_count: 20, fee_minor: 1_400_000_00, skkni_ref: "SKKNI Tata Busana", description: "Program ditutup sementara (instruktur belum tersedia).", status: "INACTIVE" });

	const students: Row[] = [];
	const enrollments: Row[] = [];
	const groups: Row[] = [];
	let seq = 0;
	let dina: Row | null = null;
	const levelRow = add("edu_grade_levels", { name: "Program kursus", sequence: 1 });
	function batch(program: Row, name: string, status: string, startDays: number, endDays: number, quota: number, members: number): Row {
		const b = add("crs_batches", { program_id: program.id, name, instructor_employee_id: (instructorFor[String(program.code)] as Row).id, starts_on: on(startDays), ends_on: on(endDays), schedule_note: rng.pick(["Senin & Rabu 15.30–17.30", "Selasa & Kamis 15.30–17.30", "Sabtu 08.00–12.00", "Senin–Jumat 13.00–15.00"]), room: rng.pick(["Lab Komputer 1", "Lab Komputer 2", "Studio Desain", "Ruang Bahasa"]), quota, status });
		const group = add("edu_study_groups", { period_id: period.id, grade_level_id: levelRow.id, name: `${program.code} · ${name}`, group_type: "PRIMARY_HOMEROOM", specialization_id: null, homeroom_employee_id: b.instructor_employee_id, quota, curriculum_id: null });
		groups.push(group);
		for (let i = 0; i < members; i++) {
			seq++;
			const isDina = program.code === "OPK" && status === "RUNNING" && i === 0;
			const p = isDina ? { name: "Dina Marlina", gender: "P" as const } : F.personName(rng);
			const stuStatus = status === "FINISHED" ? (i === members - 1 ? "DROPPED_OUT" : "GRADUATED") : "ACTIVE";
			const { student } = makeStudent(ctx, { name: p.name, gender: p.gender, minAge: 17, maxAge: 35, group, grade: String(program.name), status: stuStatus, nis: `LKP-2026-${String(seq).padStart(4, "0")}`, enrolledOn: on(startDays - 7), domain: "peserta.lkp-alhikmah.id", user: status === "FINISHED" ? null : undefined });
			students.push(student);
			if (isDina) dina = student;
			add("edu_study_group_memberships", { study_group_id: group.id, student_id: student.id, primary_period_id: period.id, joined_on: on(startDays) });
			const enrollStatus = status === "OPEN" ? "REGISTERED" : status === "RUNNING" ? (i === members - 1 ? "WITHDRAWN" : "ACTIVE") : i === members - 1 ? "FAILED" : "COMPLETED";
			const payment = status === "FINISHED" ? "PAID" : isDina ? "PARTIAL" : rng.weighted([["PAID", 55], ["PARTIAL", 30], ["UNPAID", 15]] as const);
			const e = add("crs_enrollments", { batch_id: b.id, student_id: student.id, registered_on: on(startDays - rng.int(7, 30)), payment_status: payment, final_score: null, predicate: null, status: enrollStatus });
			enrollments.push(e);
			const fee = Number(program.fee_minor);
			const paid = payment === "PAID" ? fee : payment === "PARTIAL" ? Math.round(fee / 2) : 0;
			const inv = add("mod_invoices", { invoice_number: `LKP/2026/${String(seq).padStart(5, "0")}`, student_id: student.id, total_minor: fee, paid_minor: paid, status: payment === "PAID" ? "PAID" : payment === "PARTIAL" ? "PARTIAL" : "UNPAID", channel: paid ? rng.pick(["CASH", "QRIS", "VA"]) : null, voided_at: null, void_reason: null, title: `Biaya kursus ${program.name} (${name})`, due_on: on(startDays + 30), created_at: at(startDays - 10, 10) });
			add("mod_invoice_ledgers", { invoice_id: inv.id, label: "Biaya kursus (termasuk modul & uji kompetensi)", amount_minor: fee });
			if (paid) add("mod_invoice_payments", { invoice_id: inv.id, amount_minor: paid, channel: inv.channel, reference: null, idempotency_key: rng.uuid(), paid_by_user_id: (sma.staffUsers.FINANCE as Row).id, paid_at: at(startDays - rng.int(1, 6), 11) });
		}
		const units = unitsBy[program.id] ?? [];
		const totalSessions = Number(program.sessions_count);
		const doneSessions = status === "FINISHED" ? totalSessions : status === "RUNNING" ? Math.round(totalSessions * 0.6) : 0;
		const members_ = enrollments.filter((x) => x.batch_id === b.id);
		for (let n = 1; n <= totalSessions; n++) {
			const unit = units[Math.min(units.length - 1, Math.floor(((n - 1) / totalSessions) * units.length))] as Row;
			const held = startDays + Math.round(((endDays - startDays) * (n - 1)) / totalSessions);
			const done = n <= doneSessions;
			const sess = add("crs_sessions", { batch_id: b.id, session_no: n, held_on: on(held), unit_id: unit.id, topic: `${unit.title} — pertemuan ${n}`, journal_note: done ? rng.pick(["Praktik mandiri berjalan baik.", "Dua peserta perlu pendampingan tambahan.", "Latihan soal studi kasus."]) : null, status: done ? "DONE" : n === doneSessions + 1 && status === "RUNNING" && rng.chance(0.2) ? "CANCELLED" : "PLANNED" });
			if (done) for (const m of members_) if (m.status !== "WITHDRAWN" || n < doneSessions / 2) add("crs_session_attendance", { session_id: sess.id, enrollment_id: m.id, status: rng.weighted([["HADIR", 88], ["IZIN", 5], ["SAKIT", 4], ["ALPA", 3]] as const) });
		}
		if (status !== "OPEN") {
			for (const m of members_) {
				if (m.status === "WITHDRAWN") continue;
				let total = 0;
				const assessedUnits = status === "FINISHED" ? units : units.slice(0, Math.max(1, Math.floor(units.length / 2)));
				for (const u of assessedUnits) {
					const score = m.status === "FAILED" ? rng.int(45, 66) : rng.int(68, 97);
					total += score;
					add("crs_assessments", { enrollment_id: m.id, unit_id: u.id, kind: status === "FINISHED" && u === units[units.length - 1] ? "UJI_KOMPETENSI" : rng.pick(["PRAKTIK", "PRAKTIK", "TEORI", "PROYEK"]), score, result: score >= 70 ? "KOMPETEN" : "BELUM_KOMPETEN", assessor_name: status === "FINISHED" && u === units[units.length - 1] ? "Asesor LSK (eksternal)" : String((instructorFor[String(program.code)] as Row).full_name), assessed_on: on(Math.min(-1, endDays - rng.int(0, 10))) });
				}
				if (status === "FINISHED") {
					const avg = Math.round((total / Math.max(1, assessedUnits.length)) * 10) / 10;
					m.final_score = avg;
					m.predicate = avg >= 86 ? "SANGAT_BAIK" : avg >= 71 ? "BAIK" : avg >= 56 ? "CUKUP" : "KURANG";
					if (m.status === "COMPLETED") {
						add("crs_certificates", { enrollment_id: m.id, certificate_number: `LKPAH/${program.code}/2026/${rng.digits(4)}`, kind: "KURSUS", issued_on: on(endDays + 5), qr_token: rng.hex(32), status: "ISSUED" });
						if (rng.chance(0.5)) add("crs_certificates", { enrollment_id: m.id, certificate_number: `LSK-${program.code}-${rng.digits(6)}`, kind: "KOMPETENSI", issued_on: on(endDays + 20), qr_token: rng.hex(32), status: "ISSUED" });
						if (rng.chance(0.45)) add("crs_placements", { enrollment_id: m.id, kind: rng.pick(["KERJA", "KERJA", "MAGANG", "WIRAUSAHA"]), company: rng.pick(F.COMPANIES), position: rng.pick(["Staf administrasi", "Operator data", "Desainer junior", "Kasir", "Admin gudang"]), placed_on: on(endDays + rng.int(10, 40)) });
						add("crs_ratings", { enrollment_id: m.id, instructor_score: rng.int(3, 5), material_score: rng.int(3, 5), facility_score: rng.int(2, 5), comment: rng.chance(0.5) ? rng.pick(["Instruktur sabar dan jelas.", "AC lab kurang dingin.", "Materi praktis langsung terpakai di kantor."]) : null });
					}
				}
			}
		}
		return b;
	}
	for (const [i, program] of programs.entries()) {
		batch(program, "Gelombang III 2026", "FINISHED", -150 + i * 3, -75 + i * 3, 16, 6);
		batch(program, "Gelombang IV 2026", "RUNNING", -45 + i * 2, 25 + i * 2, 16, i === 0 ? 9 : 6);
		if (i < 3) batch(program, "Gelombang I 2027", "OPEN", 30 + i * 3, 100, 16, 3);
	}
	return { unitId: "unit-lkp", period, employees, students, groups, teacherRow: ahmad, personaStudent: dina as unknown as Row, extra: { programs, enrollments } };
}
