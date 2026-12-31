// Map of portal pages (teacher/student/guardian) to real module views. The portal menu uses the portal's labels and
// structure, while its content uses existing module screens.

import { STAFF_HOME, STAFF_PAGES } from "./routes";

export type PortalTarget =
	| {
			kind: "module";
			code: string;
			view: string;
			/** Fixed query of the list, e.g. only the caller's own rows. */
			query?: Record<string, string>;
	  }
	| { kind: "portal"; endpoint: string; title: string; description?: string }
	/** The student's own study plans. */
	| { kind: "study-plan" }
	/** The student's exams, and the exam that is being taken. */
	| { kind: "exams" }
	| { kind: "exam-room"; session: string }
	/** One online class with its lessons, tasks, and quizzes. */
	| { kind: "classroom"; course: string }
	/** The shop where a guardian orders for their child. */
	| { kind: "shop" }
	| { kind: "notifications" }
	| { kind: "announcements" }
	| { kind: "profile" };

const module = (
	code: string,
	view: string,
	query?: Record<string, string>,
): PortalTarget => ({
	kind: "module",
	code,
	view,
	...(query && { query }),
});

/** Own/children's data: `/api/v1/portal/*` endpoints read the identity from the token. */
const portal = (
	endpoint: string,
	title: string,
	description?: string,
): PortalTarget => ({
	kind: "portal",
	endpoint,
	title,
	description,
});

/** An employee's own data. Teachers find it in the teaching room, everyone else under `/staff`. */
const STAFF_TARGETS: Record<(typeof STAFF_PAGES)[number], PortalTarget> = {
	"my-attendance": portal(
		"/api/v1/portal/attendance",
		"Presensi saya",
		"Catatan presensi Anda pada ruang kerja aktif.",
	),
	leave: portal(
		"/api/v1/portal/time_off/requests",
		"Cuti & izin saya",
		"Permohonan cuti yang Anda ajukan beserta status persetujuannya.",
	),
	claims: portal(
		"/api/v1/portal/expenses",
		"Klaim saya",
		"Klaim pengeluaran yang Anda ajukan dan penggantiannya.",
	),
	performance: portal(
		"/api/v1/portal/appraisals/records",
		"Penilaian kinerja",
		"Hasil evaluasi kinerja Anda pada setiap siklus penilaian.",
	),
	letters: portal(
		"/api/v1/portal/letters/requests",
		"Ajuan surat",
		"Permintaan surat yang Anda ajukan beserta statusnya.",
	),
	cards: portal(
		"/api/v1/portal/id_cards",
		"Kartu saya",
		"Kartu identitas pegawai beserta masa berlakunya.",
	),
	payslips: portal(
		"/api/v1/portal/payroll/payslips",
		"Slip gaji",
		"Rincian gaji Anda pada periode penggajian yang sudah diposting.",
	),
};

const staffRoutes = (home: string): Record<string, PortalTarget> =>
	Object.fromEntries(
		STAFF_PAGES.map((page) => [`${home}/${page}`, STAFF_TARGETS[page]]),
	);

export const PORTAL_ROUTES: Record<string, PortalTarget> = {
	...staffRoutes(STAFF_HOME),

	// --- teaching room
	...staffRoutes("/teacher"),
	"/teacher/notifications": { kind: "notifications" },
	"/teacher/announcements": { kind: "announcements" },
	"/teacher/profile": { kind: "profile" },
	"/teacher/schedule": module("academic", "jadwal-pekanan"),
	"/teacher/lecture-schedule": portal(
		"/api/v1/portal/higher_ed/teaching-schedule",
		"Jadwal kuliah",
		"Kelas yang Anda ajar pada semester berjalan dan berikutnya.",
	),
	"/teacher/grades": module("academic", "penilaian"),
	"/teacher/classes": module("academic", "rombel"),
	"/teacher/attendance": module("attendance", "catatan"),
	"/teacher/kitab": module("academic", "kitab"),
	"/teacher/halaqah": module("boarding", "halaqah"),
	"/teacher/lms": module("elearning", "kelas"),
	"/teacher/exams": module("cbt", "ujian"),
	"/teacher/advising": module("academic", "krs", { mine: "true" }),
	"/teacher/lectures": module("academic", "kelas-kuliah"),
	"/teacher/course-grades": module("academic", "nilai-mk"),
	"/teacher/lesson-plans": module("teaching_modules", "modul"),
	"/teacher/report-cards": module("academic", "rapor"),
	"/teacher/promotions": module("academic", "kenaikan"),
	"/teacher/course-sessions": module("courses", "sesi"),
	"/teacher/cohorts": module("courses", "angkatan"),
	"/teacher/competency": module("courses", "penilaian"),
	"/teacher/student-affairs": module("discipline", "poin"),

	// --- portal peserta didik
	"/student/notifications": { kind: "notifications" },
	"/student/announcements": { kind: "announcements" },
	"/student/profile": { kind: "profile" },
	"/student/memorization": portal(
		"/api/v1/portal/boarding/tahfidz",
		"Setoran hafalan",
		"Catatan setoran hafalan Anda beserta penilaiannya.",
	),
	"/student/grades": portal(
		"/api/v1/portal/academic/grades",
		"Nilai",
		"Nilai asesmen Anda per komponen penilaian.",
	),
	"/student/prayer": portal(
		"/api/v1/portal/boarding/prayer",
		"Absensi ibadah",
		"Catatan salat subuh–isya Anda.",
	),
	"/student/transcripts": portal(
		"/api/v1/portal/academic/semesters",
		"KHS & transkrip",
		"Indeks prestasi dan SKS per semester.",
	),
	"/student/exams": { kind: "exams" },
	"/student/competencies": portal(
		"/api/v1/portal/courses/assessments",
		"Kompetensi",
		"Hasil asesmen unit kompetensi kursus Anda.",
	),
	"/student/wallet": portal(
		"/api/v1/portal/wallet",
		"Dompet saya",
		"Saldo dompet digital Anda pada lembaga ini.",
	),
	"/student/schedule": portal(
		"/api/v1/portal/academic/schedules",
		"Jadwal saya",
		"Jadwal pelajaran rombel Anda.",
	),
	"/student/lecture-schedule": portal(
		"/api/v1/portal/higher_ed/schedule",
		"Jadwal kuliah",
		"Kelas dari KRS Anda yang sudah disetujui dosen PA.",
	),
	"/student/dormitory": portal(
		"/api/v1/portal/boarding/placements",
		"Asrama saya",
		"Penempatan asrama dan kamar Anda.",
	),
	"/student/student-affairs": portal(
		"/api/v1/portal/discipline/points",
		"Poin tata tertib",
		"Poin pelanggaran dan catatan tata tertib Anda.",
	),
	"/student/invoices": portal(
		"/api/v1/portal/invoicing",
		"Tagihan saya",
		"Tagihan yang menjadi kewajiban Anda beserta status pembayarannya.",
	),
	"/student/report-cards": portal(
		"/api/v1/portal/academic/report-cards",
		"Rapor saya",
		"Rapor yang sudah diterbitkan, termasuk dispensasi yang berlaku.",
	),
	"/student/letters": portal(
		"/api/v1/portal/letters/requests",
		"Ajuan surat",
		"Permintaan surat yang Anda ajukan beserta statusnya.",
	),
	"/student/cards": portal(
		"/api/v1/portal/id_cards",
		"Kartu saya",
		"Kartu identitas siswa beserta masa berlakunya.",
	),
	"/student/study-plan": { kind: "study-plan" },
	"/student/classes": portal(
		"/api/v1/portal/elearning/courses",
		"Kelas e-learning",
		"Kelas daring yang Anda ikuti.",
	),
	"/student/attendance": portal(
		"/api/v1/portal/attendance",
		"Presensi saya",
		"Catatan kehadiran Anda pada ruang kerja aktif.",
	),
	"/student/library": portal(
		"/api/v1/portal/library/catalog",
		"Katalog perpustakaan",
		"Buku dan bacaan yang tersedia di perpustakaan lembaga.",
	),
	"/student/evote": portal(
		"/api/v1/portal/evote/elections",
		"Pemilihan",
		"Pemilihan yang Anda berhak ikuti beserta status suara.",
	),
	"/student/counseling": portal(
		"/api/v1/portal/counseling/requests",
		"Konseling",
		"Permintaan sesi bimbingan konseling Anda.",
	),
	"/student/internship": portal(
		"/api/v1/portal/industry/placements",
		"PKL saya",
		"Penempatan praktik kerja lapangan Anda.",
	),

	// --- guardian portal
	"/guardian/notifications": { kind: "notifications" },
	"/guardian/profile": { kind: "profile" },
	"/guardian/memorization": portal(
		"/api/v1/portal/boarding/tahfidz",
		"Setoran hafalan anak",
		"Catatan setoran hafalan anak Anda beserta penilaiannya.",
	),
	"/guardian/grades": portal(
		"/api/v1/portal/academic/grades",
		"Nilai anak",
		"Nilai asesmen anak Anda per komponen penilaian.",
	),
	"/guardian/prayer": portal(
		"/api/v1/portal/boarding/prayer",
		"Absensi ibadah anak",
		"Catatan salat subuh–isya anak Anda.",
	),
	"/guardian/invoices": portal(
		"/api/v1/portal/invoicing",
		"Tagihan anak",
		"Tagihan anak Anda beserta status pembayarannya.",
	),
	"/guardian/report-cards": portal(
		"/api/v1/portal/academic/report-cards",
		"Rapor anak",
		"Rapor yang sudah diterbitkan untuk anak Anda, termasuk dispensasi yang berlaku.",
	),
	"/guardian/wallet": portal(
		"/api/v1/portal/wallet",
		"Dompet anak",
		"Saldo dompet digital anak Anda.",
	),
	"/guardian/attendance": portal(
		"/api/v1/portal/attendance",
		"Kehadiran anak",
		"Catatan kehadiran anak Anda.",
	),
	"/guardian/leave-permits": portal(
		"/api/v1/portal/boarding/leave-permits",
		"Izin pulang",
		"Izin pulang anak Anda beserta statusnya.",
	),
	"/guardian/visits": portal(
		"/api/v1/portal/boarding/visits",
		"Jadwal sambang",
		"Jadwal kunjungan anak Anda.",
	),
	"/guardian/dormitory": portal(
		"/api/v1/portal/boarding/placements",
		"Asrama anak",
		"Penempatan asrama dan kamar anak Anda.",
	),
	"/guardian/student-affairs": portal(
		"/api/v1/portal/discipline/points",
		"Tata tertib anak",
		"Poin pelanggaran dan catatan tata tertib anak Anda.",
	),
	"/guardian/letters": portal(
		"/api/v1/portal/letters/requests",
		"Ajuan surat",
		"Permintaan surat untuk anak Anda dan statusnya.",
	),
	"/guardian/classes": portal(
		"/api/v1/portal/elearning/courses",
		"Kelas daring anak",
		"Materi, tugas, dan kuis di kelas daring anak Anda.",
	),
	"/guardian/shop": { kind: "shop" },
	"/guardian/announcements": { kind: "announcements" },
	"/guardian/counseling": portal(
		"/api/v1/portal/counseling/requests",
		"Konseling anak",
		"Permintaan sesi bimbingan konseling untuk anak Anda.",
	),
};

/** Old portal segment (Indonesian) → standard segment (English); saved links keep working. */
const LEGACY_SEGMENTS: Record<string, string> = {
	notifikasi: "notifications",
	profil: "profile",
	"presensi-saya": "my-attendance",
	cuti: "leave",
	klaim: "claims",
	kinerja: "performance",
	surat: "letters",
	kartu: "cards",
	jadwal: "schedule",
	nilai: "grades",
	"slip-gaji": "payslips",
	kelas: "classes",
	presensi: "attendance",
	perwalian: "advising",
	"modul-ajar": "lesson-plans",
	rapor: "report-cards",
	kenaikan: "promotions",
	kesiswaan: "student-affairs",
	tahfidz: "memorization",
	ibadah: "prayer",
	khs: "transcripts",
	kompetensi: "competencies",
	dompet: "wallet",
	asrama: "dormitory",
	tagihan: "invoices",
	krs: "study-plan",
	perpustakaan: "library",
	bk: "counseling",
	pkl: "internship",
	kehadiran: "attendance",
	izin: "leave-permits",
	sambang: "visits",
	pengumuman: "announcements",
	ujian: "exams",
};

/** The standard path for an old portal path (`/teacher/cuti` → `/teacher/leave`), or `null` when already standard. */
export function canonicalPortalPath(path: string): string | null {
	const normalized = path.replace(/\/+$/, "") || "/";
	const match = /^(\/(?:teacher|student|guardian))\/([a-z-]+)$/.exec(
		normalized,
	);
	if (!match) return null;
	const next = LEGACY_SEGMENTS[match[2]];
	return next && next !== match[2] && !PORTAL_ROUTES[normalized]
		? `${match[1]}/${next}`
		: null;
}

const EXAM_ROOM = /^\/student\/exams\/([0-9a-f-]{36})$/;
const CLASSROOM = /^\/(?:student|guardian)\/classes\/([0-9a-f-]{36})$/;

/** The target for a portal path, or `null` when the page has no counterpart yet. */
export function portalTarget(path: string): PortalTarget | null {
	const normalized = path.replace(/\/+$/, "") || "/";
	const session = EXAM_ROOM.exec(normalized)?.[1];
	if (session) return { kind: "exam-room", session };
	const course = CLASSROOM.exec(normalized)?.[1];
	if (course) return { kind: "classroom", course };
	return (
		PORTAL_ROUTES[normalized] ??
		PORTAL_ROUTES[canonicalPortalPath(normalized) ?? ""] ??
		null
	);
}

/**
 * The module that must be active for the portal target to open; `null` = always available
 * (notifications, profile). `/api/v1/portal/<module>/…` routes are guarded by the server with the
 * same module (`MODULE_NOT_ENABLED`), so the first segment is the module code.
 */
export function requiredModule(target: PortalTarget | null): string | null {
	if (!target) return null;
	if (target.kind === "module") return target.code;
	if (target.kind === "exams" || target.kind === "exam-room") return "cbt";
	if (target.kind === "classroom") return "elearning";
	if (target.kind === "shop") return "parent_shop";
	if (target.kind === "study-plan") return "academic";
	if (target.kind === "portal") {
		const code = /^\/api\/v1\/portal\/([a-z_]+)/.exec(target.endpoint)?.[1];
		// The campus routes belong to the academic module.
		return code === "higher_ed" ? "academic" : (code ?? null);
	}
	return null;
}

/** May the portal link show? Paths without a counterpart (e.g. the area home) always show. */
export function portalLinkAvailable(
	href: string,
	enabledModules: readonly string[],
): boolean {
	const needed = requiredModule(portalTarget(href));
	return !needed || enabledModules.includes(needed);
}

/**
 * K-53 P2-4: one source of portal paths. All portal menu links (teacher/student/guardian)
 * go through this function so `PORTAL_ROUTES` becomes the official list of pages that
 * have content; `bun test` (`moduleNav.test.ts`) ensures this list and the menu do not
 * fall behind each other. Unmapped paths fail fast during development.
 */
export function portalHref(href: string): string {
	if (!PORTAL_ROUTES[href]) {
		throw new Error(
			`Path portal "${href}" belum punya padanan di PORTAL_ROUTES`,
		);
	}
	return href;
}
