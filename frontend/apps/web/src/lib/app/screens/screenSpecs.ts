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
	/** Table whose columns the list endpoint adds to each row. */
	joined?: string;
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
		titleFields: ["name"],
		subtitleFields: ["program_id", "quota"],
		boardColumns: ["DRAFT", "OPEN", "RUNNING", "COMPLETED", "CANCELLED"],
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
		groupField: "result",
		dateField: "assessed_on",
		titleFields: ["enrollment_id", "unit_id", "score"],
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
		dateField: "effective_on",
		groupField: "kind",
		titleFields: ["student_id", "reason"],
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
		groupField: "kind",
		titleFields: ["title", "kind", "starts_on", "ends_on"],
		related: [{ key: "periode", label: "Semester / periode" }],
		printable: true,
	},
	"academic/assessment": {
		mode: "workspace",
		title: "Penilaian per mata pelajaran",
		description: "Komponen tugas, ulangan, praktik, dan ujian yang membentuk nilai akhir.",
		icon: "check-circle",
		groupField: "kind",
		titleFields: ["name", "study_group_id", "subject"],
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
		dateField: "fill_ends_on",
		titleFields: ["name", "report_type"],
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
		dateField: "meeting_on",
		titleFields: ["name", "kind", "academic_year_to"],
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
		titleFields: ["student_id", "period_id", "ips", "ipk"],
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
		dateField: "attendance_date",
		groupField: "status",
		titleFields: ["person_id", "person_type", "attendance_date", "check_in"],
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
		titleFields: ["student_id", "summary"],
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
		groupField: "kind",
		dateField: "scheduled_at",
		titleFields: ["student_id", "topic", "counselor_employee_id"],
		related: [{ key: "sesi", label: "Daftar sesi" }],
		printable: true,
	},
	"boarding/occupancy": {
		mode: "summary",
		title: "Hunian asrama & kamar",
		description: "Kapasitas dan status asrama yang terdaftar pada lembaga aktif.",
		icon: "grid",
		groupField: "gender",
		titleFields: ["name", "capacity"],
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
		groupField: "kind",
		dateField: "recorded_on",
		titleFields: ["student_id", "surah", "ayah_from", "ayah_to", "grade"],
		related: [{ key: "halaqah", label: "Kelompok halaqah" }],
		printable: true,
	},
	"boarding/prayer": {
		mode: "workspace",
		title: "Absensi ibadah santri",
		description: "Catatan kehadiran salat berjamaah dan kegiatan ibadah harian.",
		icon: "clipboard-check",
		statusField: "status",
		dateField: "attendance_date",
		groupField: "prayer",
		titleFields: ["student_id", "prayer", "attendance_date"],
		related: [{ key: "asrama", label: "Data asrama" }],
		printable: true,
	},
	"teaching_modules/ai": {
		mode: "workspace",
		title: "Studio draf modul ajar",
		description: "Kelola draf modul ajar terstruktur, tinjau status persetujuan, dan siapkan publikasi.",
		icon: "sparkles",
		statusField: "status",
		groupField: "subject",
		titleFields: ["title", "subject", "study_group_id"],
		related: [{ key: "modul", label: "Daftar modul ajar" }],
	},

	// Accounting
	"accounting/reports": {
		mode: "summary",
		title: "Laporan & ringkasan jurnal keuangan",
		description: "Pantau jurnal terposting dan jurnal yang sudah dibalik.",
		icon: "chart",
		statusField: "status",
		dateField: "journal_date",
		groupField: "status",
		titleFields: ["journal_number", "description"],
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
		titleFields: ["direction", "total_rows", "error_rows", "transport_status"],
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
		description: "Beban kerja dosen per periode menurut bidang tridarma.",
		icon: "table",
		groupField: "period_label",
		titleFields: ["employee_id", "period_label", "pendidikan_sks", "penelitian_sks", "pengabdian_sks", "penunjang_sks"],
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
		titleFields: ["title", "author_name"],
		boardColumns: ["SUBMITTED", "UNDER_REVIEW", "ACCEPTED", "PUBLISHED", "REJECTED"],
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
		statusField: "stage",
		dateField: "created_at",
		titleFields: ["full_name", "position", "email"],
		boardColumns: ["APPLIED", "SCREENING", "INTERVIEW", "OFFER", "HIRED", "REJECTED"],
		related: [{ key: "pelamar", label: "Daftar pelamar" }],
	},
	"time_off/calendar": {
		mode: "calendar",
		title: "Kalender cuti & izin pegawai",
		description: "Urutan jadwal cuti dan izin kerja agar pergantian pengajar mudah direncanakan.",
		icon: "calendar",
		dateField: "start_date",
		statusField: "status",
		groupField: "leave_type",
		titleFields: ["employee_id", "leave_type", "start_date", "end_date", "reason"],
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
		description: "Jumlah dan harga satuan barang yang tersedia di tiap gudang.",
		icon: "box",
		joined: "mod_inventory_items",
		groupField: "warehouse_id",
		titleFields: ["name", "sku", "quantity", "unit", "price_minor"],
		related: [
			{ key: "barang", label: "Master barang" },
			{ key: "gudang", label: "Daftar gudang" },
		],
		printable: true,
	},
	"pos/stock": {
		mode: "workspace",
		title: "Stok & opname produk toko",
		description: "Lihat stok tiap barang. Buka produknya lalu pilih Koreksi stok untuk mencatat hasil hitungan atau barang rusak.",
		icon: "box",
		statusField: "status",
		groupField: "outlet_id",
		// Prices are per item, so a grand total of them would mean nothing.
		titleFields: ["name", "sku", "stock_qty", "price_minor"],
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
