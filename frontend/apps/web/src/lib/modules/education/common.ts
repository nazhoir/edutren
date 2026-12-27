// Values shared by the education module configurations.
import type { Row } from "../../shared/core/types";

export const GENDER = [
	{ value: "L", label: "Laki-laki" },
	{ value: "P", label: "Perempuan" },
];

export const DAYS = [
	"Senin",
	"Selasa",
	"Rabu",
	"Kamis",
	"Jumat",
	"Sabtu",
	"Minggu",
].map((label, i) => ({ value: String(i + 1), label }));
/** Tahfidz grades with their customary names. */
export const TAHFIDZ_GRADES = [
	{ value: "A", label: "A (mumtaz)" },
	{ value: "B", label: "B (jayyid jiddan)" },
	{ value: "C", label: "C (jayyid)" },
	{ value: "D", label: "D (maqbul)" },
];
export const ACADEMIC = {
	read: "ACADEMIC_READ",
	write: "ACADEMIC_WRITE",
} as const;
/** Marks, learning results, and teaching journals (K-82): teachers, heads, and admins only. */
export const TEACHING = {
	read: "TEACHING_READ",
	write: "TEACHING_WRITE",
} as const;
/**
 * K-61: basic academic data is set by the Foundation. Institutions linked to a Foundation
 * only read this screen; standalone institutions and foundations still write.
 */
export const ACADEMIC_FOUNDATION_MANAGED = {
	...ACADEMIC,
	foundationManaged: true,
} as const;
/**
 * K-60: academic screens that stay institution-only. Basic academic data
 * (academic years, semesters, subjects, grade levels, specializations, curricula, calendar,
 * assessment policies) is not in this list so it also shows in foundations.
 */
export const ACADEMIC_INSTITUTION_VIEWS = new Set([
	"penugasan",
	"anggota-penugasan",
	"beban-mengajar",
	"jam-pelajaran",
	"ruang",
	"rombel",
	"anggota-rombel",
	"tujuan-pembelajaran",
	"jadwal-pekanan",
	"jadwal",
	"pengganti",
	"penilaian",
	"buku-nilai",
	"komponen",
	"nilai",
	"remedial",
	"kokurikuler",
	"nilai-ekskul",
	"periode-rapor",
	"rapor",
	"templat-rapor",
	"dispensasi",
	"kenaikan",
	"proses-kenaikan",
	"keputusan-kenaikan",
	"kitab",
	"progres-kitab",
	"fakultas",
	"prodi",
	"konsentrasi",
	"mata-kuliah",
	"kelas-kuliah",
	"krs",
	"krs-item",
	"nilai-mk",
	"khs",
	"status-semester",
	"cuti-akademik",
	"tugas-akhir",
	"yudisium",
	"wisuda",
	"tracer-study",
	"mbkm",
	"kkn",
	"kkn-kelompok",
	"kkn-log",
	"bap",
]);
export const leaveDecided = (r: Row) =>
	r.status === "PENDING"
		? null
		: "Cuti yang sudah diputuskan tidak dapat diubah atau dihapus. Minta pimpinan membatalkan keputusannya dulu.";
export const BK = {
	read: "COUNSELING_READ",
	write: "COUNSELING_WRITE",
} as const;
export const BOARDING_STATUS = [
	{ value: "MUKIM", label: "Mukim" },
	{ value: "NON_MUKIM", label: "Tidak mukim" },
];
export const SCHOOLS = ["FORMAL", "PESANTREN", "DINIYAH"] as const;
export const NOT_COURSE = [
	"FORMAL",
	"PESANTREN",
	"DINIYAH",
	"HIGHER_ED",
] as const;
export const PT = ["HIGHER_ED"] as const;
export const PONDOK = ["PESANTREN"] as const;
