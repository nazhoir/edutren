// Declarative specs for the 30 module custom screens served by `SmartModuleScreen.svelte`.
// Every icon name matches `shared/ui/icons.ts`; every related link uses real `ViewConfig.key`
// values inside the same module.

export type ScreenMode = "board" | "summary" | "calendar" | "workspace";

export interface SmartScreenSpec {
	mode: ScreenMode;
	title: string;
	description: string;
	icon: string;
	statusField?: string;
	dateField?: string;
	groupField?: string;
	amountField?: string;
	titleFields?: string[];
	subtitleFields?: string[];
	boardColumns?: string[];
	related?: Array<{ key: string; label: string }>;
	printable?: boolean;
}

export const SMART_SCREEN_SPECS: Record<string, SmartScreenSpec> = {
	// Courses (LKP)
	"courses/board": {
		mode: "board",
		title: "Papan angkatan kursus",
		description: "Pantau angkatan atau gelombang kursus berdasarkan status pelaksanaan.",
		icon: "kanban",
		statusField: "status",
		dateField: "starts_on",
		titleFields: ["name", "code", "title"],
		subtitleFields: ["program_id", "quota", "capacity"],
		boardColumns: ["DRAFT", "OPEN", "RUNNING", "ACTIVE", "CLOSED", "COMPLETED"],
		related: [
			{ key: "angkatan", label: "Daftar angkatan" },
			{ key: "program", label: "Program kursus" },
		],
	},
	"courses/competency": {
		mode: "summary",
		title: "Rekap kompetensi peserta",
		description: "Ringkasan capaian kompetensi dan kelulusan dari seluruh asesmen kursus.",
		icon: "table",
		statusField: "status",
		groupField: "result",
		titleFields: ["student_id", "enrollment_id", "unit_code"],
		related: [
			{ key: "penilaian", label: "Data penilaian" },
			{ key: "sertifikat", label: "Sertifikat terbit" },
		],
		printable: true,
	},

	// Students & Academic
	"students/transfer": {
		mode: "workspace",
		title: "Pindah lembaga & mutasi siswa",
		description: "Pantau perpindahan masuk, keluar, atau lintas lembaga peserta didik.",
		icon: "repeat",
		statusField: "status",
		dateField: "effective_date",
		groupField: "transfer_type",
		titleFields: ["student_id", "reason", "destination_institution_id"],
		related: [{ key: "siswa", label: "Daftar siswa" }],
	},
	"academic/workload": {
		mode: "workspace",
		title: "Beban mengajar pendidik",
		description: "Distribusi jam dan penugasan mengajar guru atau dosen pada periode berjalan.",
		icon: "bar-chart",
		groupField: "employee_id",
		statusField: "status",
		titleFields: ["employee_id", "subject_id", "study_group_id"],
		related: [
			{ key: "penugasan", label: "Daftar penugasan" },
			{ key: "jadwal-pekanan", label: "Jadwal pekanan" },
		],
		printable: true,
	},
	"academic/calendar": {
		mode: "calendar",
		title: "Kalender akademik",
		description: "Agenda hari efektif, ujian, libur, dan kegiatan penting sepanjang tahun ajaran.",
		icon: "calendar",
		dateField: "starts_on",
		groupField: "event_type",
		statusField: "status",
		titleFields: ["title", "name", "description"],
		related: [{ key: "periode", label: "Semester / periode" }],
		printable: true,
	},
	"academic/grading-policy": {
		mode: "workspace",
		title: "Kebijakan penilaian & kurikulum",
		description: "Kelola acuan kurikulum dan standar bobot penilaian yang berlaku.",
		icon: "shield-check",
		statusField: "status",
		groupField: "level",
		titleFields: ["name", "code", "version"],
		related: [
			{ key: "kurikulum", label: "Daftar kurikulum" },
			{ key: "penilaian", label: "Komponen penilaian" },
		],
	},
	"academic/timetable": {
		mode: "calendar",
		title: "Jadwal pelajaran pekanan",
		description: "Tampilan jadwal mengajar per hari untuk memudahkan pemeriksaan bentrok ruang dan guru.",
		icon: "calendar",
		dateField: "day_of_week",
		groupField: "day_of_week",
		titleFields: ["subject_id", "study_group_id", "room_id", "starts_at"],
		subtitleFields: ["teacher_id", "employee_id", "starts_at", "ends_at"],
		related: [{ key: "jadwal", label: "Daftar jadwal" }],
		printable: true,
	},
	"academic/assessment": {
		mode: "workspace",
		title: "Penilaian per mata pelajaran",
		description: "Komponen tugas, ulangan, praktik, dan ujian yang membentuk nilai akhir.",
		icon: "check-circle",
		groupField: "kind",
		statusField: "status",
		titleFields: ["name", "title", "code"],
		related: [
			{ key: "buku-nilai", label: "Buku nilai" },
			{ key: "rapor", label: "Rapor" },
		],
	},
	"academic/gradebook": {
		mode: "workspace",
		title: "Buku nilai peserta didik",
		description: "Tinjau distribusi skor nilai per komponen dan per siswa secara menyeluruh.",
		icon: "table",
		groupField: "component_id",
		statusField: "status",
		titleFields: ["student_id", "component_id", "score"],
		related: [
			{ key: "nilai", label: "Daftar nilai" },
			{ key: "rapor", label: "Rapor" },
		],
		printable: true,
	},
	"academic/report-periods": {
		mode: "workspace",
		title: "Periode cetak rapor",
		description: "Pantau kesiapan periode penerbitan rapor tengah dan akhir semester.",
		icon: "file-text",
		statusField: "status",
		dateField: "published_at",
		titleFields: ["name", "title", "code"],
		related: [
			{ key: "rapor", label: "Rapor terbit" },
			{ key: "templat-rapor", label: "Templat rapor" },
		],
	},
	"academic/promotion": {
		mode: "workspace",
		title: "Kenaikan kelas & kelulusan",
		description: "Pantau gelombang pemrosesan kenaikan kelas, tinggal kelas, dan kelulusan.",
		icon: "trophy",
		statusField: "status",
		dateField: "processed_at",
		titleFields: ["name", "academic_year_id", "note"],
		related: [
			{ key: "keputusan-kenaikan", label: "Keputusan per siswa" },
			{ key: "rombel", label: "Rombongan belajar" },
		],
	},
	"academic/khs": {
		mode: "summary",
		title: "KHS & transkrip semester",
		description: "Rekap status semester, SKS, dan indeks prestasi mahasiswa.",
		icon: "file-text",
		statusField: "status",
		groupField: "semester_no",
		titleFields: ["student_id", "term_id", "ips", "ipk"],
		related: [{ key: "nilai-mk", label: "Nilai mata kuliah" }],
		printable: true,
	},

	// Attendance, Counseling, Boarding, Teaching Modules
	"attendance/recap": {
		mode: "summary",
		title: "Rekap presensi harian",
		description: "Proporsi hadir, izin, sakit, terlambat, dan alfa dari catatan presensi terbaru.",
		icon: "grid",
		statusField: "status",
		dateField: "recorded_on",
		groupField: "status",
		titleFields: ["person_id", "student_id", "employee_id", "recorded_on"],
		related: [{ key: "catatan", label: "Catatan presensi" }],
		printable: true,
	},
	"counseling/dashboard": {
		mode: "summary",
		title: "Beranda Bimbingan Konseling",
		description: "Ringkasan kasus aktif, tingkat prioritas, dan status penanganan BK.",
		icon: "gauge",
		statusField: "status",
		groupField: "severity",
		dateField: "opened_at",
		titleFields: ["title", "student_id", "category"],
		related: [
			{ key: "kasus", label: "Daftar kasus" },
			{ key: "sesi", label: "Sesi konseling" },
		],
		printable: true,
	},
	"counseling/report": {
		mode: "summary",
		title: "Laporan layanan BK",
		description: "Rekap sesi konseling per jenis layanan dan status tindak lanjut.",
		icon: "bar-chart",
		statusField: "status",
		groupField: "service_type",
		dateField: "session_at",
		titleFields: ["case_id", "summary", "counselor_id"],
		related: [{ key: "sesi", label: "Daftar sesi" }],
		printable: true,
	},
	"boarding/occupancy": {
		mode: "summary",
		title: "Hunian asrama & kamar",
		description: "Kapasitas dan status asrama yang terdaftar pada lembaga aktif.",
		icon: "grid",
		statusField: "status",
		groupField: "gender",
		titleFields: ["name", "code", "capacity"],
		related: [
			{ key: "asrama", label: "Daftar asrama" },
			{ key: "penempatan", label: "Penempatan santri" },
		],
		printable: true,
	},
	"boarding/tahfidz": {
		mode: "summary",
		title: "Rekap hafalan tahfidz",
		description: "Distribusi setoran hafalan, murajaah, dan capaian penilaian santri.",
		icon: "bar-chart",
		statusField: "quality",
		groupField: "kind",
		dateField: "recorded_on",
		titleFields: ["student_id", "surah", "ayah_range"],
		related: [{ key: "halaqah", label: "Kelompok halaqah" }],
		printable: true,
	},
	"boarding/prayer": {
		mode: "workspace",
		title: "Absensi ibadah santri",
		description: "Catatan kehadiran salat berjamaah dan kegiatan ibadah harian.",
		icon: "clipboard-check",
		statusField: "status",
		dateField: "recorded_on",
		groupField: "prayer_name",
		titleFields: ["student_id", "prayer_name", "recorded_on"],
		related: [{ key: "asrama", label: "Data asrama" }],
		printable: true,
	},
	"teaching_modules/ai": {
		mode: "workspace",
		title: "Studio draf modul ajar",
		description: "Kelola draf modul ajar terstruktur, tinjau status persetujuan, dan siapkan publikasi.",
		icon: "sparkles",
		statusField: "status",
		groupField: "subject_id",
		titleFields: ["title", "topic", "grade_level"],
		related: [{ key: "modul", label: "Daftar modul ajar" }],
	},

	// Accounting
	"accounting/reports": {
		mode: "summary",
		title: "Laporan & ringkasan jurnal keuangan",
		description: "Pantau jurnal terposting, status persetujuan, dan total pergerakan nominal.",
		icon: "chart",
		statusField: "status",
		dateField: "posted_at",
		groupField: "source_type",
		amountField: "total_debit_minor",
		titleFields: ["entry_number", "description", "source_type"],
		related: [
			{ key: "jurnal", label: "Jurnal umum" },
			{ key: "akun", label: "Daftar akun (CoA)" },
			{ key: "anggaran", label: "Anggaran" },
		],
		printable: true,
	},

	// Higher Education & Research
	"pddikti/dashboard": {
		mode: "summary",
		title: "Dasbor sinkronisasi PDDIKTI / EMIS",
		description: "Pantau status antrean job sinkronisasi, kegagalan pra-validasi, dan riwayat pengiriman.",
		icon: "activity",
		statusField: "status",
		groupField: "direction",
		dateField: "created_at",
		titleFields: ["id", "direction", "transport_status"],
		related: [
			{ key: "job", label: "Daftar job" },
			{ key: "konfigurasi", label: "Konfigurasi" },
			{ key: "pemetaan", label: "Pemetaan entitas" },
		],
		printable: true,
	},
	"lppm/bkd": {
		mode: "summary",
		title: "Rekap BKD dosen",
		description: "Ringkasan beban kerja dosen per periode dan status verifikasi asesor.",
		icon: "table",
		statusField: "status",
		groupField: "period",
		titleFields: ["lecturer_id", "period", "total_sks"],
		related: [
			{ key: "hibah", label: "Hibah penelitian" },
			{ key: "luaran", label: "Luaran & HKI" },
		],
		printable: true,
	},
	"journal/board": {
		mode: "board",
		title: "Papan alur naskah jurnal",
		description: "Pantau pergerakan naskah dari pengajuan, telaah sejawat, revisi, hingga terbit.",
		icon: "kanban",
		statusField: "status",
		dateField: "submitted_at",
		titleFields: ["title", "manuscript_code", "author_name"],
		boardColumns: ["SUBMITTED", "IN_REVIEW", "REVISION", "ACCEPTED", "PUBLISHED", "REJECTED"],
		related: [
			{ key: "naskah", label: "Daftar naskah" },
			{ key: "jurnal", label: "Master jurnal" },
		],
	},

	// HR & Recruitment
	"employees/multi-unit": {
		mode: "workspace",
		title: "Penugasan pegawai lintas lembaga",
		description: "Tinjau data pegawai aktif yang dapat ditugaskan di beberapa unit bawah yayasan.",
		icon: "repeat",
		statusField: "status",
		groupField: "employment_type",
		titleFields: ["full_name", "nip", "position"],
		related: [
			{ key: "pegawai", label: "Daftar pegawai" },
			{ key: "penugasan-jabatan", label: "Penugasan jabatan" },
			{ key: "mutasi", label: "Mutasi pegawai" },
		],
	},
	"recruitment/pipeline": {
		mode: "board",
		title: "Pipeline pelamar kerja",
		description: "Kelola kandidat berdasarkan tahap seleksi dari lamaran masuk hingga diterima.",
		icon: "kanban",
		statusField: "status",
		dateField: "applied_at",
		titleFields: ["full_name", "position", "email"],
		boardColumns: ["NEW", "SCREENING", "INTERVIEW", "OFFER", "HIRED", "REJECTED"],
		related: [{ key: "pelamar", label: "Daftar pelamar" }],
	},
	"time_off/calendar": {
		mode: "calendar",
		title: "Kalender cuti & izin pegawai",
		description: "Urutan jadwal cuti dan izin kerja agar pergantian pengajar mudah direncanakan.",
		icon: "calendar",
		dateField: "starts_on",
		statusField: "status",
		groupField: "leave_type",
		titleFields: ["employee_id", "leave_type", "reason"],
		related: [
			{ key: "permohonan", label: "Daftar permohonan" },
			{ key: "saldo", label: "Saldo cuti" },
		],
		printable: true,
	},

	// Inventory & POS
	"inventory/stock": {
		mode: "summary",
		title: "Saldo stok inventaris",
		description: "Rekap kuantitas dan nilai satuan barang yang tersedia di seluruh gudang.",
		icon: "box",
		groupField: "warehouse_id",
		amountField: "price_minor",
		titleFields: ["name", "sku", "unit"],
		related: [
			{ key: "barang", label: "Master barang" },
			{ key: "gudang", label: "Daftar gudang" },
		],
		printable: true,
	},
	"pos/stock": {
		mode: "workspace",
		title: "Stok & opname produk toko",
		description: "Pantau ketersediaan SKU, harga jual, dan stok menipis di outlet toko/koperasi.",
		icon: "box",
		statusField: "status",
		groupField: "outlet_id",
		amountField: "price_minor",
		titleFields: ["name", "sku", "stock_qty"],
		related: [
			{ key: "produk", label: "Master produk" },
			{ key: "outlet", label: "Daftar outlet" },
			{ key: "kasir", label: "Layar kasir" },
		],
	},
	"pos/report": {
		mode: "summary",
		title: "Laporan penjualan toko (POS)",
		description: "Ringkasan omzet, metode pembayaran, dan status void dari transaksi tercatat.",
		icon: "bar-chart",
		statusField: "status",
		groupField: "payment_method",
		dateField: "created_at",
		amountField: "total_minor",
		titleFields: ["sale_number", "payment_method", "total_minor"],
		related: [
			{ key: "penjualan", label: "Riwayat penjualan" },
			{ key: "shift", label: "Shift kasir" },
		],
		printable: true,
	},
};
