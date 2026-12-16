// Pondok Pesantren Al-Hikmah: santri mukim (sebagian juga siswa SMA/SMP — orang & NIK yang sama) dan
// santri salaf; halaqah tahfidz, asrama, ibadah, keamanan & takzir, sambang, perizinan, poskestren,
// syahriah, dan uang saku. Madrasah diniyah sengaja lembaga terpisah (lihat seed/diniyah.ts).
import type { Row } from "../../core/types";
import * as F from "../faker";
import type { SeedCtx, UnitSeed } from "./ctx";
import { linkGuardian, makeEmployee, makeStudent, pesantrenPredicate } from "./helpers";

/** Surah per juz (juz 26–30) untuk setoran tahfidz: [juz, surah, jumlah ayat]. */
const JUZ_SURAH: [number, string, number][] = [
	[30, "An-Naba'", 40], [30, "An-Nazi'at", 46], [30, "'Abasa", 42], [30, "At-Takwir", 29], [30, "Al-Infitar", 19], [30, "Al-Mutaffifin", 36],
	[29, "Al-Mulk", 30], [29, "Al-Qalam", 52], [29, "Al-Haqqah", 52], [29, "Al-Ma'arij", 44], [29, "Nuh", 28], [29, "Al-Jinn", 28],
	[28, "Al-Mujadilah", 22], [28, "Al-Hasyr", 24], [28, "Al-Mumtahanah", 13], [28, "As-Saff", 14], [28, "Al-Jumu'ah", 11],
	[27, "Adz-Dzariyat", 60], [27, "At-Tur", 49], [27, "An-Najm", 62], [27, "Al-Qamar", 55], [27, "Ar-Rahman", 78],
	[26, "Al-Ahqaf", 35], [26, "Muhammad", 38], [26, "Al-Fath", 29], [26, "Al-Hujurat", 18], [26, "Qaf", 45],
];

export function seedPondok(ctx: SeedCtx): UnitSeed {
	const { rng, add, at, on, past, sma } = ctx;
	const periods = [
		add("edu_academic_periods", { name: "2025/2026 Genap (1447 H)", starts_on: "2026-01-05", ends_on: "2026-06-20", is_active: false }),
		add("edu_academic_periods", { name: "2026/2027 Ganjil (1448 H)", starts_on: "2026-07-11", ends_on: "2026-12-19", is_active: true }),
	];
	const period = periods[1] as Row;

	// ---------------------------------------------------------------- asatidz & pengurus
	const employees: Row[] = [];
	const hire = (name: string, gender: "L" | "P", position: string, role?: string) => {
		const e = makeEmployee(ctx, { name, gender, position, role, domain: "pondok.alhikmah.or.id" });
		employees.push(e.employee);
		return e.employee;
	};
	const mudir = hire("KH. Muhammad Ridwan, Lc., M.A.", "L", "Mudir / Pengasuh Pondok", "PRINCIPAL");
	hire("Ust. Hasan Basri, S.Pd.I.", "L", "Sekretaris Pondok", "INSTITUTION_ADMIN");
	const ahmad = makeEmployee(ctx, { name: String(sma.teacher.full_name), gender: "L", position: "Ustadz Faraidh (Wustha)", person: ctx.rows("core_persons").find((p) => p.id === sma.teacher.person_id), user: null, extra: { email: sma.teacher.email, phone: sma.teacher.phone, employment_type: "GTY" } }).employee;
	employees.push(ahmad);
	const muhaffizh = [hire("Ust. Abdullah Faqih, Al-Hafizh", "L", "Muhaffizh (Ustadz Tahfidz)", "TEACHER"), hire("Ust. Yusuf Mansur, Al-Hafizh", "L", "Muhaffizh (Ustadz Tahfidz)", "TEACHER"), hire("Ust. Salman Al-Farisi, Al-Hafizh", "L", "Muhaffizh (Ustadz Tahfidz)", "TEACHER"), hire("Ustz. Hafshah Zahra, Al-Hafizhah", "P", "Muhaffizhah (Ustadzah Tahfidz)", "TEACHER"), hire("Ustz. Maryam Ulfah, Al-Hafizhah", "P", "Muhaffizhah (Ustadzah Tahfidz)", "TEACHER")];
	const musyrif = [hire("Ust. Ridho Ilahi", "L", "Musyrif Asrama", "MUSYRIF"), hire("Ust. Fahrul Rozi", "L", "Musyrif Asrama", "MUSYRIF"), hire("Ustz. Siti Aminah", "P", "Musyrifah Asrama", "MUSYRIF"), hire("Ustz. Nur Laila", "P", "Musyrifah Asrama", "MUSYRIF")];
	const keamanan = hire("Ust. Bahrul Ulum", "L", "Bagian Keamanan & Ketertiban", "MUSYRIF");
	const poskestren = hire("Ns. Rahmi Fitriani, S.Kep.", "P", "Petugas Poskestren", "HEALTH_OFFICER");
	hire("Ust. Fahmi Hidayat", "L", "Kasir Kantin Pondok", "CASHIER");
	hire("Ust. Imam Syafi'i", "L", "Pengelola Toko Kitab", "STORE_MANAGER");

	// ---------------------------------------------------------------- santri
	// Pondok tidak punya kelas diniyah; PDF, SPM, dan MDT punya lembaga sendiri (lihat seed/diniyah.ts).
	const groups: Row[] = [];
	const students: Row[] = [];
	let seq = 0;
	const hijriYear = (enrolled: string) => (enrolled >= "2026-06-16" ? 1448 : enrolled >= "2025-06-26" ? 1447 : 1446);
	function enrol(source: Row | null, name: string, gender: "L" | "P", boarding: "MUKIM" | "NON_MUKIM", enrolledOn: string): Row {
		seq++;
		const person = source ? ctx.rows("core_persons").find((p) => p.id === source.person_id) : undefined;
		const { student } = makeStudent(ctx, { name, gender, minAge: 12, maxAge: 19, group: null, grade: "Pondok", nis: `${hijriYear(enrolledOn)}.${String(seq).padStart(4, "0")}`, enrolledOn, domain: "santri.alhikmah.or.id", person, user: source ? null : undefined, extra: { boarding_status: boarding, religion: "ISLAM" } });
		students.push(student);
		return student;
	}
	// Rizky: siswa SMA X-1 sekaligus santri mukim pondok.
	const rizky = enrol(sma.me, String(sma.me.full_name), "L", "MUKIM", "2026-07-11");
	linkGuardian(ctx, rizky, sma.guardianPerson, "AYAH");
	linkGuardian(ctx, rizky, sma.mother, "IBU");
	const smaBoarders = sma.activeStudents.filter((s, i) => s.id !== sma.me.id && s.id !== sma.sibling.id && i % 3 === 0);
	for (const s of smaBoarders) {
		const santri = enrol(s, String(s.full_name), s.gender as "L" | "P", "MUKIM", String(s.enrolled_on ?? "2025-07-12"));
		linkGuardian(ctx, santri);
	}
	const smpStudents = ctx.rows("mod_students").filter((s) => s.scope_id === "unit-smp" && s.status === "ACTIVE");
	for (const s of smpStudents.filter((_, i) => i % 4 === 1)) {
		const santri = enrol(s, String(s.full_name), s.gender as "L" | "P", "MUKIM", String(s.enrolled_on ?? "2025-07-12"));
		linkGuardian(ctx, santri);
	}
	for (let i = 0; i < 14; i++) {
		const p = F.personName(rng);
		const santri = enrol(null, p.name, p.gender, i % 5 === 0 ? "NON_MUKIM" : "MUKIM", rng.pick(["2024-07-13", "2025-07-12", "2026-07-11"]));
		linkGuardian(ctx, santri);
	}
	const mukim = students.filter((s) => s.boarding_status === "MUKIM");

	// ---------------------------------------------------------------- asrama
	const dorms = [
		add("edu_dormitories", { name: "Asrama Al-Fatih", gender: "PUTRA", capacity: 40 }),
		add("edu_dormitories", { name: "Asrama Ar-Rahman", gender: "PUTRA", capacity: 36 }),
		add("edu_dormitories", { name: "Asrama Ibnu Sina (Takhassus Tahfidz)", gender: "PUTRA", capacity: 24 }),
		add("edu_dormitories", { name: "Asrama Khadijah", gender: "PUTRI", capacity: 40 }),
		add("edu_dormitories", { name: "Asrama Aisyah", gender: "PUTRI", capacity: 36 }),
	];
	for (const s of mukim) {
		const pool = dorms.filter((d) => d.gender === (s.gender === "L" ? "PUTRA" : "PUTRI"));
		const dorm = s.id === rizky.id ? (dorms[0] as Row) : (rng.pick(pool) as Row);
		add("edu_dorm_placements", { dormitory_id: dorm.id, student_id: s.id, room: s.id === rizky.id ? "Kamar 3" : `Kamar ${rng.int(1, 10)}`, starts_on: String(s.enrolled_on), ends_on: null, status: "ACTIVE" });
	}
	for (let i = 0; i < 4; i++) {
		const p = F.personName(rng, "L");
		const { student } = makeStudent(ctx, { name: p.name, gender: "L", minAge: 18, maxAge: 19, group: null, grade: "Pondok", status: "GRADUATED", nis: `1445.${String(900 + i)}`, enrolledOn: "2023-07-15", domain: "santri.alhikmah.or.id", user: null, extra: { boarding_status: "MUKIM" } });
		students.push(student);
		add("edu_dorm_placements", { dormitory_id: (dorms[1] as Row).id, student_id: student.id, room: "Kamar 7", starts_on: "2023-07-15", ends_on: "2026-06-20", status: "ENDED" });
	}
	for (let i = 0; i < 12; i++) {
		const d = dorms[i % dorms.length] as Row;
		add("pst_room_inspections", { dormitory_id: d.id, room: `Kamar ${rng.int(1, 10)}`, inspected_on: on(-Math.floor(i / 2) * 3), score: rng.int(62, 98), notes: rng.pick(["Lemari rapi, lantai bersih.", "Jemuran di dalam kamar; perlu ditertibkan.", "Kasur tidak dirapikan setelah Subuh.", "Sangat rapi — kamar teladan pekan ini."]), inspector_employee_id: (musyrif[i % musyrif.length] as Row).id });
	}

	// ---------------------------------------------------------------- tahfidz
	const halaqahs = [
		add("pst_halaqahs", { name: "Halaqah Abu Bakar", kind: "TAHFIDZ", mentor_employee_id: (muhaffizh[0] as Row).id, schedule_note: "Ba'da Subuh & ba'da Maghrib", target_juz: 3, status: "ACTIVE" }),
		add("pst_halaqahs", { name: "Halaqah Umar", kind: "TAHFIDZ", mentor_employee_id: ahmad.id, schedule_note: "Ba'da Subuh & ba'da Maghrib", target_juz: 3, status: "ACTIVE" }),
		add("pst_halaqahs", { name: "Halaqah Utsman (takhassus)", kind: "TAHFIDZ", mentor_employee_id: (muhaffizh[2] as Row).id, schedule_note: "Ba'da Subuh, Dhuha, ba'da Maghrib", target_juz: 10, status: "ACTIVE" }),
		add("pst_halaqahs", { name: "Halaqah Khadijah", kind: "TAHFIDZ", mentor_employee_id: (muhaffizh[3] as Row).id, schedule_note: "Ba'da Subuh & ba'da Ashar", target_juz: 3, status: "ACTIVE" }),
		add("pst_halaqahs", { name: "Halaqah Aisyah", kind: "TAHFIDZ", mentor_employee_id: (muhaffizh[4] as Row).id, schedule_note: "Ba'da Subuh & ba'da Ashar", target_juz: 3, status: "ACTIVE" }),
		add("pst_halaqahs", { name: "Tahsin Pemula", kind: "TAHSIN", mentor_employee_id: (muhaffizh[1] as Row).id, schedule_note: "Ahad pagi", target_juz: 0, status: "ACTIVE" }),
		add("pst_halaqahs", { name: "Halaqah Ali (ditutup)", kind: "TAHFIDZ", mentor_employee_id: null, schedule_note: null, target_juz: 2, status: "INACTIVE" }),
	];
	const halaqahOf: Record<string, Row> = {};
	for (const s of mukim) {
		const pool = s.gender === "L" ? halaqahs.slice(0, 3) : halaqahs.slice(3, 5);
		const h = s.id === rizky.id ? (halaqahs[0] as Row) : (rng.pick(pool) as Row);
		halaqahOf[s.id] = h;
		add("pst_halaqah_members", { halaqah_id: h.id, student_id: s.id, joined_on: String(s.enrolled_on) });
	}
	for (const s of mukim) {
		const isMe = s.id === rizky.id;
		const count = isMe ? 16 : rng.int(2, 6);
		let idx = isMe ? 12 : rng.int(0, JUZ_SURAH.length - 1);
		let ayah = 1;
		for (let n = 0; n < count; n++) {
			const [juz, surah, total] = JUZ_SURAH[idx] as [number, string, number];
			const kind = isMe ? (n % 4 === 3 ? "MURAJAAH" : "ZIYADAH") : rng.weighted([["ZIYADAH", 60], ["MURAJAAH", 35], ["TASMI", 5]] as const);
			const from = kind === "MURAJAAH" ? 1 : ayah;
			const to = Math.min(total, from + (kind === "MURAJAAH" ? total - 1 : rng.int(3, 8)));
			add("edu_tahfidz_logs", { student_id: s.id, surah, ayah_from: from, ayah_to: to, grade: rng.weighted([["A", 40], ["B", 40], ["C", 15], ["D", 5]] as const), note: rng.chance(0.25) ? rng.pick(["Perbaiki panjang mad thabi'i.", "Ghunnah kurang jelas.", "Lancar, pertahankan.", "Ulangi muraja'ah sebelum setoran baru."]) : null, recorded_on: on(-(count - n)), kind, juz, halaqah_id: (halaqahOf[s.id] as Row).id });
			if (kind === "ZIYADAH") {
				ayah = to + 1;
				if (ayah > total) {
					idx = Math.min(JUZ_SURAH.length - 1, idx + 1);
					ayah = 1;
				}
			}
		}
	}
	const examFor = (s: Row, juz: number, statusVal: string, days: number, score?: number) => {
		const fluency = score ?? rng.int(65, 98);
		const tajwid = score ?? rng.int(65, 98);
		const fashahah = score ?? rng.int(70, 98);
		const final = Math.round((fluency * 0.5 + tajwid * 0.3 + fashahah * 0.2) * 10) / 10;
		return add("pst_tahfidz_exams", { student_id: s.id, juz, exam_on: on(days), examiner_employee_id: (muhaffizh[rng.int(0, 2)] as Row).id, fluency_score: statusVal === "SCHEDULED" ? null : fluency, tajwid_score: statusVal === "SCHEDULED" ? null : tajwid, fashahah_score: statusVal === "SCHEDULED" ? null : fashahah, final_score: statusVal === "SCHEDULED" ? null : final, predicate: statusVal === "SCHEDULED" ? null : pesantrenPredicate(final), certificate_number: statusVal === "PASSED" ? `SYH/PPAH/1448/${rng.digits(4)}` : null, status: statusVal });
	};
	examFor(rizky, 30, "PASSED", -120, 92);
	examFor(rizky, 29, "PASSED", -35, 84);
	examFor(rizky, 28, "SCHEDULED", 6);
	for (const s of rng.sample(mukim.filter((x) => x.id !== rizky.id), 18)) {
		const status = rng.weighted([["PASSED", 60], ["REMEDIAL", 15], ["SCHEDULED", 25]] as const);
		examFor(s, rng.pick([30, 30, 29, 28]), status, status === "SCHEDULED" ? rng.int(1, 14) : -rng.int(5, 90), status === "REMEDIAL" ? rng.int(48, 58) : undefined);
	}

	// ---------------------------------------------------------------- ibadah, keamanan, sambang, izin, kesehatan
	const PRAYERS = ["SUBUH", "DZUHUR", "ASHAR", "MAGHRIB", "ISYA"];
	for (const s of mukim) {
		const days = s.id === rizky.id ? 10 : 3;
		for (let d = 0; d < days; d++) {
			for (const prayer of PRAYERS) {
				const status = s.id === rizky.id && d === 2 && prayer === "SUBUH" ? "MASBUQ" : rng.weighted([["BERJAMAAH", 88], ["MASBUQ", 6], ["TIDAK_HADIR", 3], ["UDZUR", 2], ["IZIN", 1]] as const);
				add("pst_prayer_attendance", { attendance_date: on(-d), student_id: s.id, prayer, status: s.gender === "P" && status === "TIDAK_HADIR" ? "UDZUR" : status });
			}
		}
	}
	const VIOLATIONS: [string, string, number, string][] = [
		["RINGAN", "Terlambat sholat Subuh berjamaah", 5, "Membersihkan halaman masjid ba'da Subuh"],
		["RINGAN", "Tidak mengikuti piket kamar", 5, "Piket kamar tambahan 3 hari"],
		["SEDANG", "Membawa telepon genggam ke asrama", 20, "HP disita sampai libur semester; menghafal 1 halaman"],
		["SEDANG", "Keluar pondok tanpa izin", 25, "Membersihkan kamar mandi asrama 1 pekan"],
		["BERAT", "Berkelahi dengan sesama santri", 50, "Pemanggilan wali dan skorsing 3 hari"],
		["RINGAN", "Tidak memakai seragam santri saat diniyah", 5, "Menulis ulang adab berpakaian"],
	];
	for (let i = 0; i < 18; i++) {
		const s = i === 0 ? rizky : (rng.pick(students.filter((x) => x.status === "ACTIVE")) as Row);
		const [category, violation, points, sanction] = VIOLATIONS[i === 0 ? 0 : rng.int(0, VIOLATIONS.length - 1)] as [string, string, number, string];
		const status = i === 0 ? "CLOSED" : (["OPEN", "SANCTIONED", "CLOSED", "CLOSED"][i % 4] as string);
		add("pst_violations", { occurred_on: on(i === 0 ? -8 : -rng.int(1, 50)), student_id: s.id, category, violation, points, sanction: status === "OPEN" ? null : sanction, handled_by_employee_id: keamanan.id, guardian_notified: category !== "RINGAN" || rng.chance(0.3), status });
	}
	const visitStatus = ["BOOKED", "BOOKED", "CHECKED_IN", "DONE", "DONE", "CANCELLED"];
	for (let i = 0; i < 16; i++) {
		const s = i === 0 ? rizky : (rng.pick(mukim) as Row);
		const status = i === 0 ? "BOOKED" : (visitStatus[i % visitStatus.length] as string);
		const days = status === "BOOKED" ? (i === 0 ? 2 : rng.int(1, 9)) : status === "CHECKED_IN" ? 0 : -rng.int(3, 40);
		add("pst_visits", { visit_on: on(days), slot: i === 0 ? "SIANG" : rng.pick(["PAGI", "SIANG", "SORE"]), student_id: s.id, guardian_name: i === 0 ? String(sma.guardianPerson.full_name) : F.personName(rng).name, purpose: i === 0 ? "SAMBANG" : rng.pick(["SAMBANG", "SAMBANG", "ANTAR_BARANG", "JEMPUT_PULANG"]), items_note: rng.chance(0.4) ? rng.pick(["Kitab Fathul Qarib & baju ganti", "Obat alergi", "Uang saku via dompet"]) : null, status });
	}
	const permitStatus = ["REQUESTED", "APPROVED", "REJECTED", "RETURNED"];
	for (let i = 0; i < 14; i++) {
		const s = i < 4 ? rizky : (rng.pick(mukim) as Row);
		const start = i < 4 ? ([11, -9, -25, -40][i] as number) : rng.int(-30, 10);
		const kind = i < 4 ? (["PULANG", "BEROBAT", "KELUAR", "PULANG"][i] as string) : rng.pick(["KELUAR", "PULANG", "BEROBAT"]);
		add("edu_leave_permits", { student_id: s.id, purpose: kind === "PULANG" ? rng.pick(["Libur semester ganjil", "Acara pernikahan kakak", "Keperluan keluarga"]) : kind === "BEROBAT" ? "Kontrol gigi ke klinik Cibiru" : "Membeli kitab dan perlengkapan", starts_at: at(start, kind === "KELUAR" ? 13 : 8), ends_at: at(start + (kind === "PULANG" ? 3 : 0), kind === "KELUAR" ? 17 : 16), qr_token: rng.hex(64), status: i < 4 ? (permitStatus[i] as string) : (permitStatus[i % 4] as string), kind });
	}
	for (let i = 0; i < 12; i++) add("edu_health_visits", { student_id: (i === 0 ? rizky : rng.pick(mukim)).id, complaint: rng.pick(F.COMPLAINTS), treatment: rng.pick(F.TREATMENTS), referred: rng.chance(0.15), visited_at: past(40, 0) });
	void poskestren;

	// ---------------------------------------------------------------- syahriah & uang saku
	let invSeq = 0;
	for (const s of students.filter((x) => x.status === "ACTIVE")) {
		const monthly = s.boarding_status === "MUKIM" ? 850_000_00 : 250_000_00;
		(["Oktober 2026", "November 2026", "Desember 2026"] as const).forEach((label, mi) => {
			invSeq++;
			const status = s.id === rizky.id ? (["PAID", "PAID", "UNPAID"][mi] as string) : mi === 2 ? rng.weighted([["PAID", 35], ["UNPAID", 65]] as const) : rng.weighted([["PAID", 85], ["PARTIAL", 7], ["UNPAID", 8]] as const);
			const paid = status === "PAID" ? monthly : status === "PARTIAL" ? Math.round(monthly / 2) : 0;
			const inv = add("mod_invoices", { invoice_number: `SYH/1448/${String(invSeq).padStart(5, "0")}`, student_id: s.id, total_minor: monthly, paid_minor: paid, status, channel: paid ? rng.pick(["VA", "WALLET", "CASH"]) : null, voided_at: null, void_reason: null, title: `Syahriah ${label}`, due_on: on(-70 + mi * 30 + 20), created_at: at(-70 + mi * 30, 9) });
			add("mod_invoice_ledgers", { invoice_id: inv.id, label: "Syahriah (pendidikan)", amount_minor: s.boarding_status === "MUKIM" ? 350_000_00 : monthly });
			if (s.boarding_status === "MUKIM") add("mod_invoice_ledgers", { invoice_id: inv.id, label: "Makan & asrama", amount_minor: 500_000_00 });
			if (paid) add("mod_invoice_payments", { invoice_id: inv.id, amount_minor: paid, channel: inv.channel, reference: null, idempotency_key: rng.uuid(), paid_by_user_id: (sma.staffUsers.FINANCE as Row).id, paid_at: at(-70 + mi * 30 + rng.int(1, 9), 10) });
		});
	}
	const studentPerson = new Map<string, string>(ctx.rows("mod_students").map((st) => [st.id, String(st.person_id)]));
	const walletPersons = new Set<string>(ctx.rows("mod_wallets").map((w) => studentPerson.get(String(w.person_id)) ?? ""));
	for (const s of students.filter((x) => x.status === "ACTIVE" && !walletPersons.has(String(x.person_id)))) {
		const w = add("mod_wallets", { person_id: s.id, person_type: "STUDENT", balance_minor: rng.int(4, 40) * 5_000_00, card_uid: `04${rng.hex(12).toUpperCase()}`, fingerprint_hash: null, status: "ACTIVE", pin_hash: rng.hex(32), daily_limit_minor: 25_000_00, spent_today_minor: rng.int(0, 4) * 5_000_00, spending_date: on(0), pin_failed_count: 0, pin_locked_until: null });
		for (let n = 0; n < rng.int(2, 6); n++) add("mod_wallet_transactions", { wallet_id: w.id, tx_type: n === 0 ? "TOPUP" : "DEBIT", amount_minor: n === 0 ? 200_000_00 : rng.int(3, 15) * 1_000_00, reference: n === 0 ? "Uang saku dari wali (VA)" : rng.pick(["Kantin Pondok", "Toko Kitab Al-Hikmah", "Laundry santri"]), actor_user_id: null, created_at: at(-n * 2, rng.int(7, 20)) });
	}
	add("saf_student_orgs", { name: "Organisasi Santri Pondok Al-Hikmah (OSPA)", org_type: "OPPM", period_label: "1448 H" });
	add("core_announcements", { title: "Perpulangan libur semester 24 Desember", body: "Santri dijemput wali terdaftar mulai Kamis, 24 Desember 2026 pukul 08.00 dengan QR izin pulang; kembali ke pondok Ahad, 3 Januari 2027 sebelum Maghrib.", audience: "SEMUA", pinned: true, published_at: at(-2, 9) });
	add("core_announcements", { title: "Sambang pekan ini hanya sesi siang", body: "Ahad, 13 Desember aula tamu dipakai ujian tahfidz pagi; sesi pagi ditiadakan dan kuota sesi siang ditambah.", audience: "WALI", pinned: false, published_at: at(-1, 16) });
	add("core_announcements", { title: "Syahriah Desember jatuh tempo tanggal 10", body: "Pembayaran lewat VA atau potong dompet santri; keringanan diajukan ke bendahara pondok.", audience: "WALI", pinned: false, published_at: at(-12, 8) });
	void mudir;

	return { unitId: "unit-ponpes", period, employees, students, groups, teacherRow: ahmad, personaStudent: rizky, extra: { halaqahs, dorms } };
}
