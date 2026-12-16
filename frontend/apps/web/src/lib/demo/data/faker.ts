// Kumpulan nilai contoh berbahasa Indonesia untuk data demo. Semua fiktif.
import type { Rng } from "../core/rng";

export const MALE_NAMES = [
	"Ahmad", "Muhammad", "Rizky", "Fajar", "Dimas", "Arif", "Bagus", "Hendra", "Yusuf", "Ilham",
	"Rafi", "Fikri", "Agus", "Budi", "Dedi", "Eko", "Gilang", "Hafiz", "Irfan", "Joko",
	"Kevin", "Lutfi", "Naufal", "Oki", "Pandu", "Rendi", "Satria", "Taufik", "Wahyu", "Zaki",
	"Akbar", "Bima", "Daffa", "Faris", "Hanif", "Raka", "Salman", "Umar", "Yoga", "Alif",
];

export const FEMALE_NAMES = [
	"Siti", "Nur", "Aisyah", "Putri", "Dewi", "Rina", "Fitri", "Nadia", "Salsabila", "Zahra",
	"Anisa", "Bunga", "Citra", "Dina", "Eka", "Fatimah", "Gita", "Hana", "Indah", "Kartika",
	"Laila", "Maya", "Nabila", "Oktavia", "Puspita", "Rahma", "Sari", "Tiara", "Wulan", "Yuni",
	"Alya", "Khansa", "Najwa", "Syifa", "Amelia", "Azzahra", "Keisya", "Naura", "Shafa", "Hilya",
];

export const LAST_NAMES = [
	"Pratama", "Saputra", "Wijaya", "Hidayat", "Nugroho", "Santoso", "Rahmawati", "Kurniawan", "Lestari", "Setiawan",
	"Ramadhan", "Hakim", "Maulana", "Firmansyah", "Susanto", "Utami", "Permata", "Anggraini", "Syahputra", "Wibowo",
	"Rahman", "Fauzi", "Hasanah", "Aulia", "Fadilah", "Purnomo", "Kusuma", "Mahendra", "Safitri", "Halim",
	"Siregar", "Nasution", "Lubis", "Harahap", "Simanjuntak", "Tanjung", "Sembiring", "Ginting", "Daulay", "Pane",
];

export const DEGREES = ["S.Pd.", "S.Pd.", "S.Pd.", "M.Pd.", "S.Kom.", "S.Si.", "S.Ag.", "Lc.", "S.E.", "S.Psi.", "M.Si.", "S.Sos.", "S.H.", "Dr."];

export const CITIES = [
	"Bandung", "Bogor", "Bekasi", "Depok", "Cirebon", "Tasikmalaya", "Garut", "Sukabumi", "Cianjur", "Kuningan",
	"Semarang", "Yogyakarta", "Surakarta", "Malang", "Surabaya", "Jakarta", "Tangerang", "Serang", "Medan", "Padang",
];

export const STREETS = ["Jl. Merdeka", "Jl. Pahlawan", "Jl. Diponegoro", "Jl. Sudirman", "Jl. Ahmad Yani", "Jl. Siliwangi", "Jl. Pesantren", "Jl. Cendana", "Jl. Melati", "Jl. Kenanga"];

export const SUBJECTS_FORMAL = [
	"Matematika", "Bahasa Indonesia", "Bahasa Inggris", "Fisika", "Kimia", "Biologi", "Sejarah", "Geografi",
	"Ekonomi", "Sosiologi", "PPKn", "Pendidikan Agama Islam", "PJOK", "Seni Budaya", "Informatika", "Bahasa Sunda",
];

export const SUBJECTS_PESANTREN = ["Tahfidz Al-Qur'an", "Fiqih", "Nahwu", "Shorof", "Aqidah Akhlak", "Hadits", "Tafsir", "Bahasa Arab", "Tarikh", "Imla'"];

export const SUBJECTS_PT = ["Kalkulus I", "Algoritma dan Pemrograman", "Basis Data", "Statistika Pendidikan", "Filsafat Ilmu", "Metodologi Penelitian", "Psikologi Pendidikan", "Manajemen Pendidikan", "Bahasa Inggris Akademik", "Etika Profesi"];

export const POSITIONS = [
	"Guru Matematika", "Guru Bahasa Indonesia", "Guru Bahasa Inggris", "Guru Fisika", "Guru Biologi", "Guru PAI",
	"Wali Kelas", "Guru BK", "Kepala Tata Usaha", "Staf Tata Usaha", "Bendahara", "Pustakawan", "Laboran",
	"Operator Dapodik", "Wakasek Kurikulum", "Wakasek Kesiswaan", "Musyrif Asrama", "Satpam", "Petugas Kebersihan", "Dosen Tetap",
];

export const EDUCATION_LEVELS = ["SMA", "D3", "S1", "S1", "S1", "S2", "S2", "S3"];

export const GRADE_LEVELS = ["VII", "VIII", "IX", "X", "XI", "XII"];

export const GROUP_SUFFIX = ["1", "2", "3", "IPA 1", "IPA 2", "IPS 1"];

export const DORM_NAMES = ["Asrama Al-Fatih", "Asrama Ar-Rahman", "Asrama Khadijah", "Asrama Aisyah", "Asrama Ibnu Sina", "Asrama Asy-Syifa"];

export const ROOMS = ["R.101", "R.102", "R.103", "R.201", "R.202", "Lab Komputer", "Lab IPA", "Aula", "R.301", "Perpustakaan"];

export const SURAH = [
	["Al-Fatihah", 7], ["Al-Baqarah", 286], ["Ali 'Imran", 200], ["An-Nisa'", 176], ["Al-Ma'idah", 120],
	["Al-Mulk", 30], ["Al-Qalam", 52], ["Al-Haqqah", 52], ["Al-Ma'arij", 44], ["Nuh", 28],
	["Al-Jinn", 28], ["Al-Muzzammil", 20], ["Al-Muddassir", 56], ["Al-Qiyamah", 40], ["Al-Insan", 31],
	["Al-Mursalat", 50], ["An-Naba'", 40], ["An-Nazi'at", 46], ["'Abasa", 42], ["Yasin", 83],
] as const;

export const BOOKS = [
	["Laskar Pelangi", "Andrea Hirata", "Bentang Pustaka"],
	["Bumi Manusia", "Pramoedya Ananta Toer", "Hasta Mitra"],
	["Negeri 5 Menara", "Ahmad Fuadi", "Gramedia"],
	["Ayat-Ayat Cinta", "Habiburrahman El Shirazy", "Republika"],
	["Matematika untuk SMA/MA Kelas X", "Tim Penulis Kemendikbud", "Pusbuk"],
	["Fisika Dasar", "Halliday & Resnick", "Erlangga"],
	["Sejarah Indonesia Modern", "M.C. Ricklefs", "Serambi"],
	["Tafsir Al-Mishbah Jilid 1", "M. Quraish Shihab", "Lentera Hati"],
	["Atomic Habits (terjemahan)", "James Clear", "Gramedia"],
	["Filosofi Teras", "Henry Manampiring", "Kompas"],
	["Sang Pemimpi", "Andrea Hirata", "Bentang Pustaka"],
	["Ronggeng Dukuh Paruk", "Ahmad Tohari", "Gramedia"],
	["Ensiklopedia Sains Remaja", "Tim Redaksi", "Elex Media"],
	["Pemrograman Python untuk Pemula", "Rinaldi Munir", "Informatika"],
	["Riyadhus Shalihin", "Imam An-Nawawi", "Darul Haq"],
	["Kimia Kelas XI", "Michael Purba", "Erlangga"],
	["Biologi Sel", "Campbell", "Erlangga"],
	["Bahasa Inggris Kelas XII", "Tim Penulis", "Pusbuk"],
] as const;

export const ASSET_NAMES = ["Proyektor Epson EB-X51", "Laptop Lenovo ThinkPad", "Printer Canon G2010", "AC Daikin 1 PK", "Meja Guru Jati", "Kursi Siswa Chitose", "Kamera Canon EOS", "Sound System Aula", "Mikroskop Binokuler", "Genset 5 kVA", "Router MikroTik", "Smart TV 55 inci", "Lemari Arsip Besi", "Motor Operasional", "Papan Tulis Interaktif"];

export const INVENTORY_ITEMS = [
	["ATK-001", "Kertas HVS A4 70gr", "rim"], ["ATK-002", "Spidol Whiteboard", "pcs"], ["ATK-003", "Tinta Printer Hitam", "botol"],
	["SRG-001", "Seragam Putih Abu L", "stel"], ["SRG-002", "Seragam Pramuka M", "stel"], ["BKU-001", "Buku Tulis 38 lembar", "pak"],
	["KNT-001", "Air Mineral 600ml", "dus"], ["KNT-002", "Roti Isi Cokelat", "pcs"], ["KNT-003", "Nasi Kuning", "porsi"],
	["KNT-004", "Teh Botol", "botol"], ["ATK-004", "Pulpen Standard", "pcs"], ["ATK-005", "Map Plastik", "pcs"],
] as const;

export const COMPANIES = ["PT Telkom Indonesia", "PT Astra Honda Motor", "CV Maju Jaya Komputer", "PT Pos Indonesia", "Bank Syariah Indonesia", "PT Bio Farma", "Hotel Savoy Homann", "PT Len Industri", "Dinas Kominfo Kota", "RSUD Kota", "PT Pindad", "Koperasi Sejahtera"];

export const SECTORS = ["Teknologi Informasi", "Otomotif", "Perbankan", "Perhotelan", "Kesehatan", "Manufaktur", "Pemerintahan", "Logistik"];

export const EXTRACURRICULARS = ["Pramuka", "Paskibra", "Futsal", "Rohis", "PMR", "Basket", "Paduan Suara", "Robotik", "Jurnalistik", "Pencak Silat", "Tahfidz", "English Club"];

export const DISCIPLINE = [
	["Terlambat masuk sekolah", 5], ["Tidak memakai atribut lengkap", 5], ["Tidak mengerjakan tugas", 10], ["Membolos", 25],
	["Membawa HP saat ujian", 30], ["Berkelahi", 50], ["Merokok di lingkungan sekolah", 40], ["Prestasi lomba (pengurangan)", -20],
] as const;

export const LEAVE_TYPES = ["Cuti tahunan", "Cuti sakit", "Cuti melahirkan", "Izin keperluan keluarga", "Cuti besar"];

export const BLOG_TITLES = [
	"Siswa Raih Juara 1 Olimpiade Matematika Tingkat Provinsi",
	"Pelaksanaan Asesmen Sumatif Akhir Semester Ganjil",
	"Kunjungan Industri Kelas XI ke PT Telkom",
	"Pembukaan PPDB Tahun Ajaran 2027/2028",
	"Kegiatan P5: Gaya Hidup Berkelanjutan",
	"Wisuda Tahfidz 30 Juz Angkatan Ketiga",
	"Tim Robotik Lolos ke Tingkat Nasional",
	"Bakti Sosial OSIS di Desa Mekarsari",
	"Workshop Kurikulum Merdeka untuk Guru",
	"Peringatan Hari Guru Nasional 2026",
];

export const ARTICLE_TITLES = [
	"Pengaruh Pembelajaran Berbasis Proyek terhadap Kemampuan Berpikir Kritis Siswa",
	"Analisis Kesiapan Guru dalam Implementasi Kurikulum Merdeka",
	"Model Manajemen Pesantren Berbasis Digital",
	"Efektivitas Media Pembelajaran Interaktif pada Mata Pelajaran Fisika",
	"Hubungan Literasi Digital dengan Prestasi Belajar Mahasiswa",
	"Pengembangan Instrumen Asesmen Diagnostik Matematika",
	"Strategi Penguatan Karakter melalui Kegiatan Ekstrakurikuler",
	"Evaluasi Program Tahfidz Al-Qur'an di Pondok Pesantren",
	"Penerapan Sistem Informasi Akademik di Perguruan Tinggi Swasta",
	"Peran Bimbingan Konseling dalam Mencegah Perundungan",
];

export const RESEARCH_TITLES = [
	"Pengembangan Aplikasi Presensi Wajah untuk Sekolah",
	"Pemberdayaan UMKM Desa melalui Pelatihan Pemasaran Digital",
	"Kajian Kualitas Air Sungai Citarum",
	"Pendampingan Literasi Baca Tulis Al-Qur'an di Desa Binaan",
	"Model Pembelajaran Adaptif Berbasis Kecerdasan Buatan",
	"Pelatihan Guru dalam Penyusunan Asesmen Autentik",
];

export const SENTENCES = [
	"Kegiatan berjalan lancar sesuai jadwal yang telah ditetapkan.",
	"Perlu tindak lanjut dari wali kelas dan orang tua.",
	"Dokumen pendukung sudah dilengkapi dan diverifikasi.",
	"Siswa menunjukkan perkembangan yang baik pada aspek sikap dan keterampilan.",
	"Mohon segera ditindaklanjuti sebelum batas waktu.",
	"Hasil evaluasi menunjukkan peningkatan dibanding periode sebelumnya.",
	"Catatan ini dibuat berdasarkan hasil pengamatan langsung di kelas.",
	"Rapat menyepakati pembagian tugas dan tenggat penyelesaian.",
	"Pengajuan disertai nota dan bukti pembayaran yang sah.",
	"Peserta didik aktif bertanya dan mampu menyelesaikan tugas kelompok.",
	"Perangkat perlu diperiksa teknisi karena tidak dapat menyala.",
	"Sesuai standar mutu yang ditetapkan lembaga.",
];

export const COMPLAINTS = ["Demam dan pusing", "Sakit perut", "Batuk pilek", "Luka ringan saat olahraga", "Sakit gigi", "Maag kambuh", "Alergi kulit"];

export const TREATMENTS = ["Istirahat di UKS dan diberi parasetamol", "Diberi obat maag dan teh hangat", "Dibersihkan dan diberi plester", "Dirujuk ke puskesmas terdekat", "Kompres dan pemantauan suhu"];

export const VILLAGES = ["Mekarsari", "Sukamaju", "Cibiru Wetan", "Jatisari", "Margahayu", "Sindangsari", "Karangmulya", "Pasirjati"];

export function personName(rng: Rng, gender?: "L" | "P"): { name: string; gender: "L" | "P" } {
	const g = gender ?? (rng.chance(0.5) ? "L" : "P");
	const first = rng.pick(g === "L" ? MALE_NAMES : FEMALE_NAMES);
	const middle = rng.chance(0.35) ? ` ${rng.pick(g === "L" ? MALE_NAMES : FEMALE_NAMES)}` : "";
	return { name: `${first}${middle} ${rng.pick(LAST_NAMES)}`, gender: g };
}

export function staffName(rng: Rng, gender?: "L" | "P"): { name: string; gender: "L" | "P" } {
	const p = personName(rng, gender);
	return { name: `${p.name}, ${rng.pick(DEGREES)}`, gender: p.gender };
}

/** NIK 16 digit dengan kode wilayah Jawa Barat dan tanggal lahir (perempuan +40). */
export function nik(rng: Rng, birth: Date, gender: "L" | "P"): string {
	const region = rng.pick(["3273", "3204", "3201", "3217", "3277", "3206"]);
	const kec = String(rng.int(1, 30)).padStart(2, "0");
	const day = birth.getUTCDate() + (gender === "P" ? 40 : 0);
	const date = `${String(day).padStart(2, "0")}${String(birth.getUTCMonth() + 1).padStart(2, "0")}${String(birth.getUTCFullYear()).slice(2)}`;
	return `${region}${kec}${date}${String(rng.int(1, 9999)).padStart(4, "0")}`;
}

export function phone(rng: Rng): string {
	return `08${rng.pick(["12", "13", "21", "22", "52", "53", "57", "77", "78", "95"])}${rng.digits(8)}`;
}

export function emailFor(name: string, domain = "contoh.sch.id"): string {
	const base = name
		.toLowerCase()
		.replace(/,.*$/, "")
		.replace(/[^a-z ]/g, "")
		.trim()
		.split(/\s+/)
		.slice(0, 2)
		.join(".");
	return `${base}@${domain}`;
}

export function sentence(rng: Rng, count = 1): string {
	return rng.sample(SENTENCES, count).join(" ");
}

export function birthDate(rng: Rng, minAge: number, maxAge: number): Date {
	const year = 2026 - rng.int(minAge, maxAge);
	return new Date(Date.UTC(year, rng.int(0, 11), rng.int(1, 28)));
}
