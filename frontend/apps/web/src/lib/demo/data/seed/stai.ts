// STAI Al-Hikmah: SIAKAD lengkap — prodi, kurikulum OBE & mata kuliah, kelas kuliah, KRS + persetujuan
// dosen PA, nilai huruf mutu (A–E), KHS/IPS/IPK, status semester, cuti, TA, yudisium, wisuda, tracer study,
// PMB, UKT, KKN, MBKM, BAP, serta PDDIKTI/LPPM/jurnal/repositori/SPMI (dipindah dari data SMA).
import type { Row } from "../../core/types";
import * as F from "../faker";
import type { SeedCtx, UnitSeed } from "./ctx";
import { makeEmployee, makeStudent, ptLetter } from "./helpers";

type Mk = [string, string, number, string];
/** Mata kuliah per semester: [kode, nama, sks, jenis]. */
const CURRICULUM: Record<string, Record<number, Mk[]>> = {
	PAI: {
		1: [["MKU101", "Pancasila", 2, "MKU"], ["PAI101", "Pengantar Studi Islam", 3, "WAJIB"], ["PAI102", "Bahasa Arab I", 2, "WAJIB"], ["PAI103", "Ilmu Pendidikan", 3, "WAJIB"]],
		2: [["MKU102", "Bahasa Indonesia", 2, "MKU"], ["PAI201", "Ulumul Qur'an", 2, "WAJIB"], ["PAI202", "Bahasa Arab II", 2, "WAJIB"], ["PAI203", "Psikologi Pendidikan", 3, "WAJIB"]],
		3: [["PAI301", "Statistik Pendidikan", 3, "WAJIB"], ["PAI302", "Fiqih Ibadah", 3, "WAJIB"], ["PAI303", "Hadits Tarbawi", 2, "WAJIB"], ["PAI304", "Strategi Pembelajaran PAI", 3, "WAJIB"]],
		4: [["MKU201", "Kewarganegaraan", 2, "MKU"], ["PAI401", "Evaluasi Pembelajaran PAI", 3, "WAJIB"], ["PAI402", "Media Pembelajaran", 2, "WAJIB"], ["PAI403", "Tafsir Tarbawi", 2, "WAJIB"]],
		5: [["PAI501", "Metodologi Penelitian", 3, "WAJIB"], ["PAI502", "Pengembangan Kurikulum PAI", 3, "WAJIB"], ["PAI503", "Manajemen Pendidikan Islam", 2, "WAJIB"], ["PAI504", "Microteaching", 2, "WAJIB"]],
		6: [["PAI601", "Penelitian Tindakan Kelas", 3, "WAJIB"], ["PAI602", "Kapita Selekta PAI", 2, "PILIHAN"], ["PAI603", "Bimbingan dan Konseling", 2, "WAJIB"], ["PAI604", "Kewirausahaan", 2, "PILIHAN"]],
		7: [["PAI701", "Seminar Proposal", 2, "WAJIB"], ["PAI702", "Praktik Pengalaman Lapangan", 4, "WAJIB"], ["PAI703", "Kuliah Kerja Nyata", 4, "WAJIB"]],
		8: [["PAI801", "Skripsi", 6, "WAJIB"]],
	},
	PGMI: {
		1: [["MKU101", "Pancasila", 2, "MKU"], ["PGM101", "Pengantar Studi Islam", 3, "WAJIB"], ["PGM102", "Konsep Dasar Matematika MI", 3, "WAJIB"], ["PGM103", "Perkembangan Peserta Didik", 3, "WAJIB"]],
		2: [["MKU102", "Bahasa Indonesia", 2, "MKU"], ["PGM201", "Konsep Dasar IPA MI", 3, "WAJIB"], ["PGM202", "Bahasa Arab MI", 2, "WAJIB"], ["PGM203", "Psikologi Pendidikan", 3, "WAJIB"]],
		3: [["PGM301", "Statistik Pendidikan", 3, "WAJIB"], ["PGM302", "Pembelajaran Matematika MI", 3, "WAJIB"], ["PGM303", "Pembelajaran Bahasa Indonesia MI", 3, "WAJIB"], ["PGM304", "Fiqih MI", 2, "WAJIB"]],
		4: [["MKU201", "Kewarganegaraan", 2, "MKU"], ["PGM401", "Pembelajaran IPA MI", 3, "WAJIB"], ["PGM402", "Evaluasi Pembelajaran MI", 3, "WAJIB"], ["PGM403", "Media Pembelajaran MI", 2, "WAJIB"]],
		5: [["PGM501", "Metodologi Penelitian", 3, "WAJIB"], ["PGM502", "Pembelajaran Tematik", 3, "WAJIB"], ["PGM503", "Pendidikan Inklusi", 2, "WAJIB"], ["PGM504", "Microteaching", 2, "WAJIB"]],
		6: [["PGM601", "Penelitian Tindakan Kelas", 3, "WAJIB"], ["PGM602", "Manajemen Kelas", 2, "WAJIB"], ["PGM603", "Bimbingan Konseling MI", 2, "WAJIB"], ["PGM604", "Kewirausahaan", 2, "PILIHAN"]],
		7: [["PGM701", "Seminar Proposal", 2, "WAJIB"], ["PGM702", "Praktik Pengalaman Lapangan", 4, "WAJIB"], ["PGM703", "Kuliah Kerja Nyata", 4, "WAJIB"]],
		8: [["PGM801", "Skripsi", 6, "WAJIB"]],
	},
	ESY: {
		1: [["MKU101", "Pancasila", 2, "MKU"], ["ESY101", "Pengantar Ekonomi Islam", 3, "WAJIB"], ["ESY102", "Matematika Ekonomi", 3, "WAJIB"], ["ESY103", "Bahasa Arab I", 2, "WAJIB"]],
		2: [["MKU102", "Bahasa Indonesia", 2, "MKU"], ["ESY201", "Mikroekonomi Islam", 3, "WAJIB"], ["ESY202", "Pengantar Akuntansi", 3, "WAJIB"], ["ESY203", "Ushul Fiqih", 2, "WAJIB"]],
		3: [["ESY301", "Fiqih Muamalah", 3, "WAJIB"], ["ESY302", "Akuntansi Syariah", 3, "WAJIB"], ["ESY303", "Statistik Ekonomi", 3, "WAJIB"], ["ESY304", "Makroekonomi Islam", 3, "WAJIB"]],
		4: [["MKU201", "Kewarganegaraan", 2, "MKU"], ["ESY401", "Manajemen Keuangan Syariah", 3, "WAJIB"], ["ESY402", "Pasar Modal Syariah", 3, "WAJIB"], ["ESY403", "Ekonomi Pembangunan", 2, "WAJIB"]],
		5: [["ESY501", "Perbankan Syariah", 3, "WAJIB"], ["ESY502", "Ekonometrika", 3, "WAJIB"], ["ESY503", "Metodologi Penelitian Ekonomi", 3, "WAJIB"], ["ESY504", "Zakat dan Wakaf", 2, "WAJIB"]],
	},
};
const PRODI_NUM: Record<string, string> = { PAI: "101", PGMI: "102", ESY: "201" };
const SLOTS: [number, number][] = [
	[450, 600],
	[615, 715],
	[780, 930],
	[945, 1045],
];

export function seedStai(ctx: SeedCtx): UnitSeed {
	const { rng, add, at, on, past, sma } = ctx;

	// ---------------------------------------------------------------- periode (semester akademik)
	const periodByKey: Record<string, Row> = {};
	for (const year of [2023, 2024, 2025, 2026]) {
		for (const sem of ["Ganjil", "Genap"] as const) {
			if (year === 2026 && sem === "Genap") continue;
			const startY = sem === "Ganjil" ? year : year + 1;
			periodByKey[`${year}-${sem}`] = add("edu_academic_periods", { name: `Semester ${sem} ${year}/${year + 1}`, starts_on: sem === "Ganjil" ? `${startY}-09-01` : `${startY}-02-15`, ends_on: sem === "Ganjil" ? `${startY + 1}-01-31` : `${startY}-07-15`, is_active: year === 2026 });
		}
	}
	const period = periodByKey["2026-Ganjil"] as Row;
	const periodFor = (entry: number, semester: number): Row => {
		const year = entry + Math.floor((semester - 1) / 2);
		return periodByKey[`${year}-${semester % 2 === 1 ? "Ganjil" : "Genap"}`] as Row;
	};
	const levelRows = [1, 3, 5, 7].map((n) => add("edu_grade_levels", { name: `Semester ${n}`, sequence: n }));
	const curriculum = add("cur_curricula", { framework_type: "OBE_HIGHER_ED", name: "Kurikulum OBE STAI 2024", grading_scale_config: { skala: "A–E", bobot: { tugas: 25, uts: 30, uas: 35, partisipasi: 10 }, huruf: [["A", 85, 4], ["A-", 80, 3.75], ["B+", 75, 3.5], ["B", 70, 3], ["B-", 65, 2.75], ["C+", 60, 2.5], ["C", 55, 2], ["D", 40, 1], ["E", 0, 0]], predikat_lulus: { MEMUASKAN: 2.76, SANGAT_MEMUASKAN: 3.01, PUJIAN: 3.51 } } });

	// ---------------------------------------------------------------- dosen & tendik
	const employees: Row[] = [];
	const hire = (name: string, gender: "L" | "P", position: string, role?: string, extra: Record<string, unknown> = {}) => {
		const e = makeEmployee(ctx, { name, gender, position, role, domain: "stai-alhikmah.ac.id", extra });
		employees.push(e.employee);
		return e.employee;
	};
	const ketua = hire("Dr. H. Asep Saepudin, M.Ag.", "L", "Ketua STAI", "PRINCIPAL", { nidn: "2105047501", functional_position: "LEKTOR_KEPALA" });
	hire("Rahmat Hidayat, M.Kom.", "L", "Kepala BAAK", "INSTITUTION_ADMIN");
	hire("Fitri Handayani, S.E.", "P", "Staf BAAK", "STAFF");
	const dosenSpec: [string, "L" | "P", string][] = [
		["Dr. Halimah, M.Pd.", "P", "LEKTOR_KEPALA"],
		["Dr. Ujang Saepulloh, M.Pd.I.", "L", "LEKTOR"],
		["Nina Marliana, M.Pd.", "P", "LEKTOR"],
		["Dede Kurniawan, M.E.Sy.", "L", "ASISTEN_AHLI"],
		["Hj. Iis Rohaeni, M.Ag.", "P", "LEKTOR"],
		["Asep Jamaludin, Lc., M.A.", "L", "ASISTEN_AHLI"],
		["Rina Nurhayati, M.Ak.", "P", "ASISTEN_AHLI"],
		["Prof. Dr. H. Mahmud, M.Si.", "L", "GURU_BESAR"],
	];
	const dosen = dosenSpec.map(([name, gender, jab]) => hire(name, gender, "Dosen Tetap", "TEACHER", { nidn: `04${rng.digits(8)}`, functional_position: jab }));
	const ahmad = makeEmployee(ctx, { name: String(sma.teacher.full_name), gender: "L", position: "Dosen Statistik Pendidikan (DTPS)", person: ctx.rows("core_persons").find((p) => p.id === sma.teacher.person_id), user: null, extra: { email: sma.teacher.email, phone: sma.teacher.phone, employment_type: "GTY", nidn: "0417048802", functional_position: "ASISTEN_AHLI", education: "S2 Pendidikan Matematika" } }).employee;
	employees.push(ahmad);
	const lecturers = [ahmad, ...dosen];

	// ---------------------------------------------------------------- fakultas, prodi, MK
	const faculties = [add("pt_faculties", { name: "Fakultas Tarbiyah", code: "FT", dean_employee_id: (dosen[0] as Row).id }), add("pt_faculties", { name: "Fakultas Syariah dan Ekonomi Islam", code: "FSEI", dean_employee_id: (dosen[1] as Row).id })];
	const programs: Record<string, Row> = {
		PAI: add("pt_study_programs", { faculty_id: (faculties[0] as Row).id, name: "Pendidikan Agama Islam", code: "PAI", level: "S1", accreditation: "Unggul", head_employee_id: (dosen[2] as Row).id }),
		PGMI: add("pt_study_programs", { faculty_id: (faculties[0] as Row).id, name: "Pendidikan Guru Madrasah Ibtidaiyah", code: "PGMI", level: "S1", accreditation: "Baik Sekali", head_employee_id: (dosen[4] as Row).id }),
		ESY: add("pt_study_programs", { faculty_id: (faculties[1] as Row).id, name: "Ekonomi Syariah", code: "ESY", level: "S1", accreditation: "Baik", head_employee_id: (dosen[3] as Row).id }),
	};
	add("pt_study_programs", { faculty_id: (faculties[1] as Row).id, name: "Ma'had Aly Marhalah Ula", code: "MAU", level: "MAHAD_ALY", accreditation: null, head_employee_id: null });
	for (const [code, name] of [["PAI", "Manajemen Pendidikan Islam"], ["PGMI", "Pendidikan Anak"], ["ESY", "Perbankan Syariah"]] as const) add("pt_concentrations", { study_program_id: (programs[code] as Row).id, name });
	const courseBy: Record<string, Row> = {};
	for (const [prodi, semesters] of Object.entries(CURRICULUM)) {
		for (const [sem, list] of Object.entries(semesters)) {
			for (const [code, name, sks, kind] of list) {
				courseBy[`${prodi}:${code}`] = add("pt_courses", { study_program_id: (programs[prodi] as Row).id, code, name, sks, semester: Number(sem), kind, prerequisite_code: name.endsWith("II") ? code.replace(/2(\d\d)$/, "1$1") : name === "Skripsi" ? `${prodi === "PGMI" ? "PGM" : prodi}701` : null, cpmk: `Mahasiswa mampu menguasai konsep ${name.toLowerCase()} dan menerapkannya dalam konteks pendidikan/ekonomi Islam.`, status: "ACTIVE" });
			}
		}
	}

	// ---------------------------------------------------------------- angkatan (kelas mahasiswa) & mahasiswa
	const cohorts: [string, number, number][] = [
		["PAI", 2026, 1],
		["PAI", 2025, 3],
		["PAI", 2024, 5],
		["PAI", 2023, 7],
		["PGMI", 2025, 3],
		["PGMI", 2023, 7],
		["ESY", 2026, 1],
		["ESY", 2024, 5],
	];
	const smaAlumni = sma.students.filter((s) => s.status === "GRADUATED");
	const students: Row[] = [];
	const cohortGroups: Row[] = [];
	const cohortOf: Record<string, { prodi: string; entry: number; semester: number; group: Row }> = {};
	let zaki: Row | null = null;
	const seqBy: Record<string, number> = {};
	cohorts.forEach(([prodi, entry, semester], ci) => {
		const advisor = prodi === "PAI" && entry === 2025 ? ahmad : (lecturers[(ci + 1) % lecturers.length] as Row);
		const group = add("edu_study_groups", { period_id: period.id, grade_level_id: (levelRows[(semester - 1) / 2] as Row).id, name: `${prodi} ${entry} A`, group_type: "PRIMARY_HOMEROOM", specialization_id: null, homeroom_employee_id: advisor.id, quota: 40, curriculum_id: curriculum.id });
		cohortGroups.push(group);
		for (let i = 0; i < 8; i++) {
			const key = `${prodi}${entry}`;
			seqBy[key] = (seqBy[key] ?? 0) + 1;
			const isZaki = prodi === "PAI" && entry === 2025 && i === 0;
			const fromSma = entry === 2026 && i < 2 ? smaAlumni[(ci === 0 ? 0 : 2) + i] : undefined;
			const p = isZaki ? { name: "Muhammad Zaki", gender: "L" as const } : fromSma ? { name: String(fromSma.full_name), gender: fromSma.gender as "L" | "P" } : F.personName(rng);
			const status = isZaki ? "ACTIVE" : i === 7 && entry === 2024 ? "ON_LEAVE" : i === 6 && entry === 2023 ? "DROPPED_OUT" : "ACTIVE";
			const { student } = makeStudent(ctx, { name: p.name, gender: p.gender, minAge: 18 + (2026 - entry), maxAge: 19 + (2026 - entry), group, grade: String(group.name), status, nis: `${String(entry).slice(2)}${PRODI_NUM[prodi]}${String(seqBy[key]).padStart(4, "0")}`, enrolledOn: `${entry}-09-01`, domain: "mhs.stai-alhikmah.ac.id", person: fromSma ? ctx.rows("core_persons").find((x) => x.id === fromSma.person_id) : undefined, user: fromSma ? null : undefined, extra: { study_program_id: (programs[prodi] as Row).id, entry_year: entry, advisor_employee_id: advisor.id } });
			students.push(student);
			cohortOf[student.id] = { prodi, entry, semester, group };
			add("edu_study_group_memberships", { study_group_id: group.id, student_id: student.id, primary_period_id: period.id, joined_on: `${entry}-09-01` });
			if (isZaki) zaki = student;
		}
	});
	const alumni: Row[] = [];
	for (let i = 0; i < 6; i++) {
		const p = F.personName(rng);
		const prodi = i < 4 ? "PAI" : "ESY";
		const { student } = makeStudent(ctx, { name: p.name, gender: p.gender, minAge: 22, maxAge: 24, group: null, grade: `${prodi} 2022`, status: "GRADUATED", nis: `22${PRODI_NUM[prodi]}${String(i + 1).padStart(4, "0")}`, enrolledOn: "2022-09-01", domain: "mhs.stai-alhikmah.ac.id", user: null, extra: { study_program_id: (programs[prodi] as Row).id, entry_year: 2022 } });
		alumni.push(student);
		students.push(student);
	}
	const me = zaki as unknown as Row;

	// ---------------------------------------------------------------- kelas kuliah, nilai, KRS, semester
	const offeringsCurrent: Row[] = [];
	const schedules: Row[] = [];
	const day = (i: number) => (i % 5) + 1;
	let slotIdx = 0;
	function offer(prodi: string, entry: number, semester: number, group: Row): Row[] {
		const list = CURRICULUM[prodi]?.[semester] ?? [];
		const p = periodFor(entry, semester);
		const isCurrent = p.id === period.id;
		return list.map(([code], i) => {
			const course = courseBy[`${prodi}:${code}`] as Row;
			const lecturer = /Statistik Pendidikan/.test(String(course.name)) ? ahmad : (dosen[(i + semester + entry) % dosen.length] as Row);
			const [start, end] = SLOTS[slotIdx % SLOTS.length] as [number, number];
			const dow = day(slotIdx);
			slotIdx++;
			const offering = add("pt_class_offerings", { period_id: p.id, course_id: course.id, class_name: "A", lecturer_employee_id: lecturer.id, capacity: 40, day_of_week: dow, starts_minute: start, ends_minute: end, room: `Ruang ${rng.pick(["T.101", "T.102", "T.201", "E.103", "Lab Micro"])}`, status: isCurrent ? "OPEN" : "CLOSED" });
			if (isCurrent) {
				offeringsCurrent.push(offering);
				schedules.push(add("edu_schedules", { period_id: p.id, study_group_id: group.id, subject: String(course.name), employee_id: lecturer.id, day_of_week: dow, starts_minute: start, ends_minute: end, room: offering.room }));
			}
			return offering;
		});
	}
	for (const [prodi, entry, semester] of cohorts) {
		const group = cohortGroups[cohorts.findIndex(([p, e]) => p === prodi && e === entry)] as Row;
		const members = students.filter((s) => cohortOf[s.id]?.group.id === group.id);
		const memberTotals: Record<string, { points: number; sks: number }> = {};
		for (let sem = 1; sem <= semester; sem++) {
			const offerings = offer(prodi, entry, sem, group);
			const p = periodFor(entry, sem);
			const isCurrent = sem === semester;
			for (const s of members) {
				if (s.status === "DROPPED_OUT" && sem > 5) continue;
				let semPoints = 0;
				let semSks = 0;
				for (const o of offerings) {
					const course = ctx.rows("pt_courses").find((c) => c.id === o.course_id) as Row;
					const base = rng.int(55, 96) + (s.id === me.id ? 4 : 0);
					const tugas = Math.min(100, base + rng.int(-5, 6));
					const uts = Math.min(100, base + rng.int(-8, 6));
					const uas = Math.min(100, base + rng.int(-8, 6));
					const part = Math.min(100, base + rng.int(0, 8));
					const final = Math.round((tugas * 0.25 + uts * 0.3 + uas * 0.35 + part * 0.1) * 100) / 100;
					const { letter, point } = ptLetter(final);
					const mineDraft = isCurrent && o.lecturer_employee_id === ahmad.id;
					if (isCurrent) {
						add("pt_grades", { offering_id: o.id, student_id: s.id, assignment_score: tugas, midterm_score: uts, final_exam_score: null, participation_score: mineDraft && rng.chance(0.4) ? null : part, final_score: null, letter: null, grade_point: null, status: "DRAFT" });
					} else {
						add("pt_grades", { offering_id: o.id, student_id: s.id, assignment_score: tugas, midterm_score: uts, final_exam_score: uas, participation_score: part, final_score: final, letter, grade_point: point, status: "FINAL" });
						semPoints += point * Number(course.sks);
						semSks += Number(course.sks);
					}
				}
				const totals = (memberTotals[s.id] ??= { points: 0, sks: 0 });
				totals.points += semPoints;
				totals.sks += semSks;
				const cutiNow = isCurrent && s.status === "ON_LEAVE";
				add("pt_student_semesters", { student_id: s.id, period_id: p.id, semester_no: sem, sks_taken: isCurrent ? offerings.reduce((n, o) => n + Number((ctx.rows("pt_courses").find((c) => c.id === o.course_id) as Row).sks), 0) : semSks, ips: isCurrent ? null : Math.round((semPoints / Math.max(1, semSks)) * 100) / 100, ipk: isCurrent ? (totals.sks ? Math.round((totals.points / totals.sks) * 100) / 100 : null) : Math.round((totals.points / Math.max(1, totals.sks)) * 100) / 100, sks_total: totals.sks, status: cutiNow ? "CUTI" : s.status === "DROPPED_OUT" && isCurrent ? "DROP_OUT" : "AKTIF" });
			}
		}
		// KRS semester berjalan
		const current = offeringsCurrent.filter((o) => ctx.rows("pt_courses").find((c) => c.id === o.course_id)?.study_program_id === programs[prodi]?.id && periodFor(entry, semester).id === o.period_id && CURRICULUM[prodi]?.[semester]?.some(([code]) => code === ctx.rows("pt_courses").find((c) => c.id === o.course_id)?.code));
		members.forEach((s, i) => {
			if (s.status !== "ACTIVE") return;
			const sks = current.reduce((n, o) => n + Number((ctx.rows("pt_courses").find((c) => c.id === o.course_id) as Row).sks), 0);
			const status = s.id === me.id ? "SUBMITTED" : i === 1 ? "SUBMITTED" : i === 2 && entry === 2026 ? "DRAFT" : i === 3 && entry === 2024 ? "REJECTED" : "APPROVED";
			const krs = add("pt_krs_entries", { student_id: s.id, study_program_id: (programs[prodi] as Row).id, period_id: period.id, semester, total_sks: sks, status });
			for (const o of current) add("pt_krs_items", { krs_id: krs.id, offering_id: o.id, status: "ACTIVE" });
		});
	}

	// ---------------------------------------------------------------- cuti, TA, yudisium, wisuda, tracer
	const leaveStudents = students.filter((s) => s.status === "ON_LEAVE");
	for (const s of leaveStudents) add("pt_academic_leaves", { student_id: s.id, period_id: period.id, reason: "Membantu usaha keluarga selama satu semester", status: "APPROVED" });
	add("pt_academic_leaves", { student_id: (students.find((s) => cohortOf[s.id]?.entry === 2025 && s.id !== me.id) as Row).id, period_id: period.id, reason: "Rencana cuti semester genap karena melahirkan", status: "SUBMITTED" });
	add("pt_academic_leaves", { student_id: (students.find((s) => cohortOf[s.id]?.entry === 2024) as Row).id, period_id: period.id, reason: "Bekerja di luar kota", status: "REJECTED" });
	const stages = ["PROPOSAL", "SEMINAR", "DEFENSE", "REVISION", "PROPOSAL", "SEMINAR"];
	const finalYear = students.filter((s) => cohortOf[s.id]?.semester === 7 && s.status === "ACTIVE");
	const theses = finalYear.map((s, i) => add("pt_theses", { student_id: s.id, study_program_id: s.study_program_id, title: F.ARTICLE_TITLES[i % F.ARTICLE_TITLES.length], advisor_employee_id: (lecturers[i % lecturers.length] as Row).id, stage: stages[i % stages.length], decided_on: null }));
	const ceremonies = [add("pt_ceremonies", { name: "Wisuda Sarjana ke-11", held_on: "2026-10-17", venue: "Gedung Serbaguna Al-Hikmah", quota: 300, status: "DONE" }), add("pt_ceremonies", { name: "Wisuda Sarjana ke-12", held_on: "2027-10-16", venue: "Gedung Serbaguna Al-Hikmah", quota: 300, status: "PLANNED" })];
	alumni.forEach((s, i) => {
		const thesis = add("pt_theses", { student_id: s.id, study_program_id: s.study_program_id, title: F.ARTICLE_TITLES[(i + 4) % F.ARTICLE_TITLES.length], advisor_employee_id: (dosen[i % dosen.length] as Row).id, stage: "GRADUATED", decided_on: on(-100 - i * 5) });
		theses.push(thesis);
		const gpa = [3.72, 3.55, 3.41, 3.18, 2.94, 3.61][i] as number;
		add("pt_yudisium_graduations", { student_id: s.id, thesis_id: thesis.id, gpa, graduated_on: "2026-08-29", ijazah_no: `STAI-AH/S1/2026/${String(120 + i).padStart(4, "0")}`, skpi: { prestasi: i === 0 ? ["Juara 2 MTQ Mahasiswa Jawa Barat"] : [], organisasi: ["DEMA"] }, ceremony_id: (ceremonies[0] as Row).id, predicate: gpa > 3.5 ? "PUJIAN" : gpa > 3 ? "SANGAT_MEMUASKAN" : "MEMUASKAN" });
		add("pt_tracer_studies", { student_id: s.id, graduated_year: 2026, employment_status: ["BEKERJA", "BEKERJA", "STUDI_LANJUT", "WIRAUSAHA", "BELUM_BEKERJA", "BEKERJA"][i], waiting_months: [2, 4, 0, 1, null, 3][i], job_relevance: i === 4 ? null : rng.pick(["SANGAT_ERAT", "ERAT", "CUKUP"]), employer: i === 4 ? null : rng.pick(["MTs Al-Hikmah", "SD IT Cendekia", "Bank Syariah Indonesia", "Usaha katering keluarga", "Pascasarjana UIN Bandung"]), responded_on: on(-rng.int(5, 40)) });
	});
	const rplStatus = ["PROPOSED", "APPROVED", "REJECTED"];
	for (let i = 0; i < 6; i++) add("pt_mbkm_rpl_conversions", { student_id: (finalYear[i % Math.max(1, finalYear.length)] ?? students[i] as Row).id, activity: rng.pick(["Magang di Kemenag Kota", "Kampus Mengajar Angkatan 8", "Pertukaran Mahasiswa Merdeka", "Studi Independen Bersertifikat"]), sks: rng.int(4, 20), evidence_key: "mbkm/sertifikat.pdf", status: rplStatus[i % 3] });
	const kknBatches = [add("pt_kkn_batches", { name: "KKN Tematik 2026", starts_on: on(-40), ends_on: on(5) }), add("pt_kkn_batches", { name: "KKN Reguler 2027", starts_on: on(60), ends_on: on(100) })];
	const kknGroups = F.VILLAGES.slice(0, 4).map((village, i) => add("pt_kkn_groups", { batch_id: (kknBatches[i < 3 ? 0 : 1] as Row).id, village, dpl_employee_id: (lecturers[i] as Row).id }));
	for (let i = 0; i < 12; i++) add("pt_kkn_daily_logs", { group_id: (kknGroups[i % 3] as Row).id, log_date: on(-i * 2), activity: rng.pick(["Sosialisasi program literasi di balai desa", "Mengajar TPA anak-anak", "Pendataan UMKM desa", "Kerja bakti dan penanaman pohon", "Pelatihan pemasaran daring"]), photo_key: "kkn/foto.jpg", latitude: -6.93 + rng.next() / 100, longitude: 107.72 + rng.next() / 100 });
	for (const s of rng.sample(schedules, 10)) add("pt_bap_logs", { schedule_id: s.id, held_on: on(-rng.int(1, 40)), topic: rng.pick(["Pengantar dan kontrak kuliah", "Konsep dasar", "Studi kasus", "Diskusi kelompok", "Presentasi tugas"]), attendance_summary: `${rng.int(6, 8)} hadir, ${rng.int(0, 2)} izin`, signed_document_key: rng.chance(0.6) ? "bap/ttd.pdf" : null });

	// ---------------------------------------------------------------- PMB & UKT
	const waves = [
		add("ppdb_waves", { name: "PMB 2027 — Jalur Prestasi", track: "PRESTASI", opens_on: on(-60), closes_on: on(-10), quota: 40, form_fee_minor: 200_000_00, status: "CLOSED" }),
		add("ppdb_waves", { name: "PMB 2027 — Gelombang 1 Reguler", track: "REGULER", opens_on: on(-9), closes_on: on(80), quota: 150, form_fee_minor: 250_000_00, status: "OPEN" }),
		add("ppdb_waves", { name: "PMB 2027 — KIP Kuliah", track: "AFIRMASI", opens_on: on(90), closes_on: on(140), quota: 30, form_fee_minor: 0, status: "DRAFT" }),
	];
	const appStatus = ["SUBMITTED", "VERIFIED", "TESTED", "ACCEPTED", "REJECTED", "ENROLLED"];
	for (let i = 0; i < 20; i++) {
		const p = F.personName(rng);
		const status = i < 12 ? (appStatus[i % 6] as string) : rng.pick(["SUBMITTED", "VERIFIED"]);
		add("ppdb_applications", { wave_id: (waves[i < 12 ? 0 : 1] as Row).id, registration_number: `PMB27-${String(i + 1).padStart(4, "0")}`, nik: F.nik(rng, F.birthDate(rng, 17, 19), p.gender), full_name: p.name, birth_date: "2008-03-14", gender: p.gender, origin_school: i === 0 ? "SMA Al-Hikmah" : `MA ${rng.pick(["Negeri", "Al-Ma'arif", "Persis"])} ${rng.int(1, 20)} ${rng.pick(F.CITIES)}`, guardian_name: F.personName(rng, "L").name, guardian_phone: F.phone(rng), test_score: ["TESTED", "ACCEPTED", "REJECTED", "ENROLLED"].includes(status) ? rng.int(55, 96) : null, status, note: null, study_program_id: (programs[rng.pick(["PAI", "PAI", "PGMI", "ESY"])] as Row).id, created_at: past(60, 1) });
	}
	let ukt = 0;
	for (const s of students.filter((x) => x.status === "ACTIVE" || x.status === "ON_LEAVE")) {
		ukt++;
		const total = s.status === "ON_LEAVE" ? 500_000_00 : 3_500_000_00;
		const status = s.id === me.id ? "PARTIAL" : rng.weighted([["PAID", 70], ["PARTIAL", 18], ["UNPAID", 12]] as const);
		const paid = status === "PAID" ? total : status === "PARTIAL" ? Math.round(total * 0.5) : 0;
		const inv = add("mod_invoices", { invoice_number: `UKT/2026/${String(ukt).padStart(5, "0")}`, student_id: s.id, total_minor: total, paid_minor: paid, status, channel: paid ? rng.pick(["VA", "QRIS"]) : null, voided_at: null, void_reason: null, title: s.status === "ON_LEAVE" ? "Biaya cuti akademik Ganjil 2026/2027" : "UKT Semester Ganjil 2026/2027", due_on: on(s.id === me.id ? 9 : -30), created_at: at(-95, 9) });
		add("mod_invoice_ledgers", { invoice_id: inv.id, label: inv.title, amount_minor: total });
		if (paid) add("mod_invoice_payments", { invoice_id: inv.id, amount_minor: paid, channel: inv.channel, reference: `8808${rng.digits(12)}`, idempotency_key: rng.uuid(), paid_by_user_id: (sma.staffUsers.FINANCE as Row).id, paid_at: at(-90 + rng.int(0, 30), 10) });
	}

	// ---------------------------------------------------------------- PDDIKTI, LPPM, jurnal, repositori, SPMI
	const configs = [
		add("pddikti_sync_configs", { entity: "mahasiswa", endpoint_url: "https://feeder.stai-alhikmah.ac.id:8100/ws/live2.php", bridge_token_ciphertext: "enc", feeder_mode: "NEO_FEEDER", is_active: true }),
		add("pddikti_sync_configs", { entity: "nilai", endpoint_url: "https://feeder.stai-alhikmah.ac.id:8100/ws/live2.php", bridge_token_ciphertext: "enc", feeder_mode: "NEO_FEEDER", is_active: true }),
		add("pddikti_sync_configs", { entity: "dosen", endpoint_url: "https://emis.kemenag.go.id/api/pendis", bridge_token_ciphertext: "enc", feeder_mode: "EMIS_PENDIS", is_active: false }),
	];
	const jobStatus = ["QUEUED", "RUNNING", "SUCCESS", "SUCCESS", "FAILED", "SUCCESS"];
	for (let i = 0; i < 12; i++) {
		const status = jobStatus[i % jobStatus.length] as string;
		const total = rng.int(40, 400);
		const errorsN = status === "FAILED" ? rng.int(3, 20) : status === "SUCCESS" && i % 4 === 3 ? 2 : 0;
		add("pddikti_sync_jobs", { config_id: (configs[i % 2] as Row).id, direction: i % 3 === 2 ? "PULL" : "PUSH", status, preflight_passed: status !== "FAILED" || i % 2 === 0, total_rows: total, error_rows: errorsN, errors: errorsN ? [{ baris: 12, pesan: "NIK mahasiswa tidak ditemukan di PDDIKTI" }, { baris: 31, pesan: "Kode mata kuliah tidak terdaftar" }].slice(0, Math.min(2, errorsN)) : [], started_at: status === "QUEUED" ? null : at(-i, 10), finished_at: status === "SUCCESS" || status === "FAILED" ? at(-i, 10, 25) : null, payload: { semester: "20261", jumlah: total }, transport_status: status === "SUCCESS" ? "SENT" : status === "FAILED" ? "ERROR" : "PENDING", transport_attempts: status === "FAILED" ? 3 : status === "SUCCESS" ? 1 : 0, last_error: status === "FAILED" ? "HTTP 502 dari feeder setelah 3 percobaan" : null, created_at: at(-i, 9, 55) });
	}
	for (let i = 0; i < 20; i++) add("pddikti_entity_mappings", { entity: ["mahasiswa", "dosen", "mata_kuliah", "kelas"][i % 4], local_uuid: rng.uuid(), pddikti_uuid: rng.uuid() });
	const grantStatus = ["PROPOSED", "REVIEWED", "APPROVED", "CONTRACTED", "MONEV", "CLOSED", "REJECTED", "PROPOSED"];
	const grants = grantStatus.map((status, i) => add("lppm_grants", { title: F.RESEARCH_TITLES[i % F.RESEARCH_TITLES.length], scheme: i % 2 ? "PKM" : "PENELITIAN", leader_employee_id: (lecturers[i % lecturers.length] as Row).id, members: `${F.staffName(rng).name}; ${F.staffName(rng).name}`, budget: rng.int(5, 40) * 1_000_000, status, review_note: status === "REJECTED" ? "Metodologi belum jelas." : status === "REVIEWED" ? "Layak didanai dengan revisi anggaran." : null, contract_file_key: ["CONTRACTED", "MONEV", "CLOSED"].includes(status) ? "lppm/kontrak.pdf" : null, starts_on: on(-rng.int(30, 200)), ends_on: on(rng.int(30, 200)) }));
	const outTypes = ["PUBLIKASI", "BUKU", "PATEN", "HKI"];
	for (let i = 0; i < 8; i++) add("lppm_outputs_hki", { grant_id: i < 6 ? (grants[i % grants.length] as Row).id : null, output_type: outTypes[i % 4], title: F.ARTICLE_TITLES[i % F.ARTICLE_TITLES.length], identifier: i % 4 === 0 ? `10.31004/jp.v${rng.int(3, 9)}i${rng.int(1, 4)}.${rng.digits(4)}` : i % 4 === 3 ? `EC00${rng.digits(9)}` : null, published_on: on(-rng.int(10, 300)), evidence_key: "lppm/bukti.pdf" });
	for (const e of lecturers) add("lppm_bkd_summaries", { employee_id: e.id, period_label: "2026/2027 Ganjil", pendidikan_sks: rng.int(8, 12), penelitian_sks: rng.int(2, 4), pengabdian_sks: rng.int(1, 3), penunjang_sks: rng.int(1, 3), sister_payload: {} });
	const standards = [
		add("qa_spmi_standards", { doc_type: "KEBIJAKAN", title: "Kebijakan SPMI STAI Al-Hikmah", version: "2.0", file_key: "spmi/kebijakan.pdf", approved_on: on(-300) }),
		add("qa_spmi_standards", { doc_type: "MANUAL", title: "Manual Penetapan Standar", version: "1.2", file_key: "spmi/manual.pdf", approved_on: on(-290) }),
		add("qa_spmi_standards", { doc_type: "STANDAR", title: "Standar Proses Pembelajaran", version: "1.1", file_key: "spmi/standar-proses.pdf", approved_on: on(-280) }),
		add("qa_spmi_standards", { doc_type: "STANDAR", title: "Standar Penilaian", version: "1.0", file_key: "spmi/standar-penilaian.pdf", approved_on: on(-280) }),
		add("qa_spmi_standards", { doc_type: "STANDAR", title: "Standar Penelitian", version: "1.0", file_key: null, approved_on: null }),
	];
	const actStatus = ["PROPOSED", "APPROVED", "DONE"];
	for (let i = 0; i < 8; i++) add("lppm_campus_activities", { title: rng.pick(["Seminar Nasional Pendidikan Islam", "Pelatihan Penulisan Artikel Ilmiah", "Bakti Sosial Ramadhan", "Workshop Kurikulum OBE", "Kuliah Umum Moderasi Beragama"]), activity_date: on(rng.int(-60, 40)), budget: rng.int(2, 20) * 500_000, status: actStatus[i % 3], approval_id: null, journal_id: null, report_file_key: i % 3 === 2 ? "lppm/laporan.pdf" : null, photo_key: i % 3 === 2 ? "lppm/foto.jpg" : null, evidence_standard_id: i % 2 ? (standards[2] as Row).id : null });
	const journalsJ = [add("jrn_journals", { name: "Jurnal Tarbiyah Al-Hikmah", issn: "2745-1234", eissn: "2745-5678", doi_prefix: "10.31004", ojs_url: "https://jurnal.stai-alhikmah.ac.id/tarbiyah" }), add("jrn_journals", { name: "Al-Iqtishad: Jurnal Ekonomi Syariah", issn: null, eissn: "2810-0011", doi_prefix: null, ojs_url: null })];
	const issues = [add("jrn_issues", { journal_id: (journalsJ[0] as Row).id, volume: 5, number: 1, year: 2026, published_on: "2026-06-30" }), add("jrn_issues", { journal_id: (journalsJ[0] as Row).id, volume: 5, number: 2, year: 2026, published_on: null }), add("jrn_issues", { journal_id: (journalsJ[1] as Row).id, volume: 2, number: 1, year: 2026, published_on: null })];
	const subStatus = ["SUBMITTED", "UNDER_REVIEW", "UNDER_REVIEW", "ACCEPTED", "REJECTED", "PUBLISHED"];
	for (let i = 0; i < 12; i++) {
		const status = subStatus[i % subStatus.length] as string;
		const author = F.staffName(rng);
		const sub = add("jrn_submissions", { journal_id: (journalsJ[i % 2] as Row).id, issue_id: status === "PUBLISHED" ? (issues[0] as Row).id : status === "ACCEPTED" ? (issues[1] as Row).id : null, title: F.ARTICLE_TITLES[i % F.ARTICLE_TITLES.length], abstract: `Penelitian ini bertujuan menganalisis ${String(F.ARTICLE_TITLES[i % F.ARTICLE_TITLES.length]).toLowerCase()}. Metode yang digunakan adalah kuantitatif dengan sampel 120 responden. ${F.sentence(rng)}`, author_name: author.name, author_email: F.emailFor(author.name, "gmail.com"), double_blind: i % 5 !== 4, status, submitted_at: past(120, 5) });
		if (status !== "SUBMITTED") {
			for (let r = 0; r < 2; r++) {
				const done = status !== "UNDER_REVIEW" || r === 0;
				add("jrn_peer_reviews", { submission_id: sub.id, reviewer_ref: `reviewer-${rng.digits(3)}@mitra.ac.id`, recommendation: done ? (status === "REJECTED" ? "REJECT" : rng.pick(["ACCEPT", "MINOR_REVISION", "MAJOR_REVISION"])) : null, comments: done ? "Kajian pustaka perlu diperbarui dengan rujukan 5 tahun terakhir." : null, due_on: on(rng.int(-10, 20)), completed_at: done ? past(30) : null });
			}
		}
	}
	const repoTypes = ["SKRIPSI", "SKRIPSI", "TESIS", "DISERTASI", "RISALAH", "KKN"];
	const repoStatus = ["PUBLISHED", "PUBLISHED", "DRAFT", "WITHDRAWN"];
	for (let i = 0; i < 12; i++) {
		const authorName = i < alumni.length ? String((alumni[i] as Row).full_name) : F.personName(rng).name;
		const item = add("repo_items", { item_type: repoTypes[i % repoTypes.length], title: F.ARTICLE_TITLES[(i + 3) % F.ARTICLE_TITLES.length], authors: authorName, abstract: F.sentence(rng, 3), keywords: "pendidikan; pembelajaran; evaluasi", dc_metadata: { creator: authorName, date: "2026", publisher: "STAI Al-Hikmah" }, thesis_id: i < theses.length ? (theses[i] as Row).id : null, status: repoStatus[i % 4] });
		["Bab 1 Pendahuluan", "Bab 2 Kajian Pustaka", "Bab 5 Simpulan"].forEach((chapter, c) => add("repo_item_files", { item_id: item.id, chapter, file_key: `repo/${item.id.slice(0, 8)}-bab${c + 1}.pdf`, access_level: c === 0 ? "PUBLIC" : c === 1 ? "CAMPUS" : i % 3 === 0 ? "EMBARGOED" : "CAMPUS", embargo_until: c === 2 && i % 3 === 0 ? "2027-12-31" : null }));
	}
	const cyclesQ = [add("qa_ami_cycles", { name: "AMI 2025", starts_on: "2025-10-01", ends_on: "2025-11-30", status: "CLOSED" }), add("qa_ami_cycles", { name: "AMI 2026", starts_on: on(-30), ends_on: on(20), status: "RUNNING" }), add("qa_ami_cycles", { name: "AMI 2027", starts_on: "2027-10-01", ends_on: "2027-11-30", status: "PLANNED" })];
	const findStatus = ["OPEN", "IN_PROGRESS", "CLOSED"];
	for (let i = 0; i < 10; i++) {
		const f = add("qa_ami_findings", { cycle_id: (cyclesQ[i < 4 ? 0 : 1] as Row).id, standard_id: (standards[2 + (i % 2)] as Row).id, finding_type: i % 3 === 0 ? "OB" : "KTS", description: rng.pick(["RPS belum memuat CPMK terukur", "Rekap kehadiran dosen tidak lengkap", "Soal UAS belum divalidasi tim", "Evaluasi kepuasan mahasiswa belum ditindaklanjuti"]), root_cause: rng.chance(0.6) ? "Belum ada SOP monitoring berkala" : null, status: i < 4 ? "CLOSED" : (findStatus[i % 3] as string) });
		if (f.status !== "OPEN") {
			add("qa_ptk_actions", { finding_id: f.id, action: "Menyusun SOP dan melakukan sosialisasi ke dosen", evidence_key: "ami/bukti.pdf", verified_at: f.status === "CLOSED" ? past(20) : null, verified_by: f.status === "CLOSED" ? "Dr. Halimah, M.Pd." : null });
			if (f.status === "IN_PROGRESS") add("qa_ptk_actions", { finding_id: f.id, action: "Pelatihan penyusunan RPS berbasis OBE", evidence_key: null, verified_at: null, verified_by: null });
		}
	}
	add("qa_rtm_minutes", { cycle_id: (cyclesQ[0] as Row).id, held_on: "2025-12-15", minutes: "RTM menetapkan 4 rencana tindak lanjut hasil AMI 2025.", attendees: ["Ketua", "Wakil Ketua I", "Kepala LPM", "Kaprodi PAI", "Kaprodi ESY"] });
	add("qa_rtm_minutes", { cycle_id: null, held_on: on(-15), minutes: "Persiapan akreditasi prodi PGMI.", attendees: ["Ketua", "Kepala LPM", "Kaprodi PGMI"] });
	const accreds = [add("qa_spme_accreditations", { instrument: "LAMDIK", status: "SUBMITTED", ledger: { kriteria: 9, terisi: 9 }, score: 348.5 }), add("qa_spme_accreditations", { instrument: "BAN_PT", status: "DRAFT", ledger: { kriteria: 9, terisi: 4 }, score: null }), add("qa_spme_accreditations", { instrument: "LAMEMBA", status: "ASSESSED", ledger: { kriteria: 9, terisi: 9 }, score: 361 })];
	for (const [i, code] of ["STUDENTS", "EMPLOYEES", "GRANTS", "PUBLICATIONS"].entries()) add("qa_lkps_snapshots", { accreditation_id: (accreds[0] as Row).id, table_code: code, payload: { count: [students.length, lecturers.length, 8, 8][i] }, source_modules: [["students", "employees", "lppm_activities", "lppm_activities"][i]], score_simulation: null, generated_at: past(10) });
	add("saf_student_orgs", { name: "DEMA STAI Al-Hikmah", org_type: "BEM", period_label: "2026/2027" });
	add("saf_student_orgs", { name: "HMPS Pendidikan Agama Islam", org_type: "BEM", period_label: "2026/2027" });
	void ketua;

	return { unitId: "unit-stai", period, employees, students, groups: cohortGroups, teacherRow: ahmad, personaStudent: me, extra: { homeroom: cohortGroups[1], offerings: offeringsCurrent, alumni, programs: Object.values(programs), schedules, curriculum } };
}
