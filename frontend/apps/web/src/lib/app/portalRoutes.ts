// Peta halaman portal (guru/siswa/wali) ke tampilan modul nyata. Menu portal memakai label dan
// struktur yang sama dengan `/demo`, sedangkan isinya memakai layar modul yang sudah ada.

export type PortalTarget =
	| { kind: "module"; code: string; view: string }
	| { kind: "portal"; endpoint: string; title: string; description?: string }
	| { kind: "notifications" }
	| { kind: "profile" };

const module = (code: string, view: string): PortalTarget => ({ kind: "module", code, view });

/** Data milik sendiri/anak: endpoint `/api/v1/portal/*` membaca identitas dari token. */
const portal = (endpoint: string, title: string, description?: string): PortalTarget => ({
	kind: "portal",
	endpoint,
	title,
	description,
});

export const PORTAL_ROUTES: Record<string, PortalTarget> = {
	// --- ruang pengajar
	"/teacher/notifikasi": { kind: "notifications" },
	"/teacher/profil": { kind: "profile" },
	"/teacher/presensi-saya": portal("/api/v1/portal/attendance", "Presensi saya", "Catatan presensi Anda pada ruang kerja aktif."),
	"/teacher/cuti": portal("/api/v1/portal/time_off/requests", "Cuti & izin saya", "Permohonan cuti yang Anda ajukan beserta status persetujuannya."),
	"/teacher/klaim": portal("/api/v1/portal/expenses", "Klaim saya", "Klaim pengeluaran yang Anda ajukan dan penggantiannya."),
	"/teacher/kinerja": portal("/api/v1/portal/appraisals/records", "Penilaian kinerja", "Hasil evaluasi kinerja dan supervisi akademik Anda."),
	"/teacher/surat": portal("/api/v1/portal/letters/requests", "Ajuan surat", "Permintaan surat yang Anda ajukan beserta statusnya."),
	"/teacher/kartu": portal("/api/v1/portal/id_cards", "Kartu saya", "Kartu identitas pegawai beserta masa berlakunya."),
	"/teacher/jadwal": module("academic", "jadwal"),
	"/teacher/nilai": module("academic", "nilai"),
	"/teacher/slip-gaji": portal("/api/v1/portal/payroll/payslips", "Slip gaji", "Rincian gaji Anda pada periode penggajian yang sudah diposting."),
	"/teacher/kelas": module("academic", "rombel"),
	"/teacher/presensi": module("attendance", "catatan"),
	"/teacher/kitab": module("academic", "kitab"),
	"/teacher/halaqah": module("boarding", "halaqah"),
	"/teacher/lms": module("elearning", "kelas"),
	"/teacher/ujian": module("cbt", "ujian"),
	"/teacher/perwalian": module("academic", "krs"),
	"/teacher/modul-ajar": module("teaching_modules", "modul"),
	"/teacher/rapor": module("academic", "rapor"),
	"/teacher/kenaikan": module("academic", "proses-kenaikan"),
	"/teacher/kesiswaan": module("student_affairs", "poin"),

	// --- portal peserta didik
	"/student/notifikasi": { kind: "notifications" },
	"/student/profil": { kind: "profile" },
	"/student/tahfidz": portal("/api/v1/portal/boarding/tahfidz", "Setoran hafalan", "Catatan setoran hafalan Anda beserta penilaiannya."),
	"/student/nilai": portal("/api/v1/portal/academic/grades", "Nilai", "Nilai asesmen Anda per komponen penilaian."),
	"/student/ibadah": portal("/api/v1/portal/boarding/prayer", "Absensi ibadah", "Catatan salat subuh–isya Anda."),
	"/student/khs": portal("/api/v1/portal/academic/semesters", "KHS & transkrip", "Indeks prestasi dan SKS per semester."),
	"/student/ujian": portal("/api/v1/portal/cbt/attempts", "Ujian & hasil", "Percobaan ujian CBT beserta nilainya."),
	"/student/kompetensi": portal("/api/v1/portal/courses/assessments", "Kompetensi", "Hasil asesmen unit kompetensi kursus Anda."),
	"/student/dompet": portal("/api/v1/portal/wallet", "Dompet saya", "Saldo dompet digital Anda pada lembaga ini."),
	"/student/jadwal": portal("/api/v1/portal/academic/schedules", "Jadwal saya", "Jadwal pelajaran rombel Anda."),
	"/student/asrama": portal("/api/v1/portal/boarding/placements", "Asrama saya", "Penempatan asrama dan kamar Anda."),
	"/student/kesiswaan": portal("/api/v1/portal/student_affairs/discipline-points", "Poin tata tertib", "Poin pelanggaran dan catatan tata tertib Anda."),
	"/student/tagihan": portal("/api/v1/portal/invoicing", "Tagihan saya", "Tagihan yang menjadi kewajiban Anda beserta status pembayarannya."),
	"/student/rapor": portal("/api/v1/portal/academic/report-cards", "Rapor saya", "Rapor yang sudah diterbitkan, termasuk dispensasi yang berlaku."),
	"/student/surat": portal("/api/v1/portal/letters/requests", "Ajuan surat", "Permintaan surat yang Anda ajukan beserta statusnya."),
	"/student/kartu": portal("/api/v1/portal/id_cards", "Kartu saya", "Kartu identitas siswa beserta masa berlakunya."),
	"/student/krs": portal("/api/v1/portal/academic/krs", "KRS saya", "Kartu rencana studi per semester."),
	"/student/kelas": portal("/api/v1/portal/elearning/courses", "Kelas e-learning", "Kelas daring yang Anda ikuti."),
	"/student/presensi": portal("/api/v1/portal/attendance", "Presensi saya", "Catatan kehadiran Anda pada ruang kerja aktif."),
	"/student/perpustakaan": portal("/api/v1/portal/library/catalog", "Katalog perpustakaan", "Buku dan bacaan yang tersedia di perpustakaan lembaga."),
	"/student/evote": portal("/api/v1/portal/student_affairs/evote/elections", "Pemilihan", "Pemilihan yang Anda berhak ikuti beserta status suara."),
	"/student/bk": portal("/api/v1/portal/counseling/requests", "Konseling", "Permintaan sesi bimbingan konseling Anda."),
	"/student/pkl": portal("/api/v1/portal/industry/placements", "PKL saya", "Penempatan praktik kerja lapangan Anda."),

	// --- portal wali
	"/guardian/notifikasi": { kind: "notifications" },
	"/guardian/profil": { kind: "profile" },
	"/guardian/tahfidz": portal("/api/v1/portal/boarding/tahfidz", "Setoran hafalan anak", "Catatan setoran hafalan anak Anda beserta penilaiannya."),
	"/guardian/nilai": portal("/api/v1/portal/academic/grades", "Nilai anak", "Nilai asesmen anak Anda per komponen penilaian."),
	"/guardian/ibadah": portal("/api/v1/portal/boarding/prayer", "Absensi ibadah anak", "Catatan salat subuh–isya anak Anda."),
	"/guardian/tagihan": portal("/api/v1/portal/invoicing", "Tagihan anak", "Tagihan anak Anda beserta status pembayarannya."),
	"/guardian/rapor": portal("/api/v1/portal/academic/report-cards", "Rapor anak", "Rapor yang sudah diterbitkan untuk anak Anda, termasuk dispensasi yang berlaku."),
	"/guardian/dompet": portal("/api/v1/portal/wallet", "Dompet anak", "Saldo dompet digital anak Anda."),
	"/guardian/kehadiran": portal("/api/v1/portal/attendance", "Kehadiran anak", "Catatan kehadiran anak Anda."),
	"/guardian/izin": portal("/api/v1/portal/boarding/leave-permits", "Izin pulang", "Izin pulang anak Anda beserta statusnya."),
	"/guardian/sambang": portal("/api/v1/portal/boarding/visits", "Jadwal sambang", "Jadwal kunjungan anak Anda."),
	"/guardian/asrama": portal("/api/v1/portal/boarding/placements", "Asrama anak", "Penempatan asrama dan kamar anak Anda."),
	"/guardian/kesiswaan": portal("/api/v1/portal/student_affairs/discipline-points", "Tata tertib anak", "Poin pelanggaran dan catatan tata tertib anak Anda."),
	"/guardian/surat": portal("/api/v1/portal/letters/requests", "Ajuan surat", "Permintaan surat untuk anak Anda dan statusnya."),
	"/guardian/pengumuman": { kind: "notifications" },
	"/guardian/bk": portal("/api/v1/portal/counseling/requests", "Konseling anak", "Permintaan sesi bimbingan konseling untuk anak Anda."),
};

/** Target untuk sebuah path portal, atau `null` bila halaman belum punya padanan. */
export function portalTarget(path: string): PortalTarget | null {
	const normalized = path.replace(/\/+$/, "") || "/";
	return PORTAL_ROUTES[normalized] ?? null;
}
