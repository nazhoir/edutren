// Work that spans several screens, in the order it is done. The guide on each screen
// (`WorkflowGuide.svelte`) and the module home read from here, so the wording must follow what the
// server really checks: name buttons as they are labelled, and never promise an automatic effect
// that does not exist.
import type { InstitutionCategory } from "@edutren/i18n-terms";
import { FACET_TABLES, facetOfTable } from "../../modules/facets";
import {
	moduleByCode,
	type RegisteredModule,
	type ViewConfig,
} from "../../modules/index";
import {
	foundationManagedInContext,
	type LiveNavInput,
	liveViewLabel,
	openViews,
	viewAllowedInContext,
} from "./liveNav";
import { viewHref } from "../viewSlugs";

export interface WorkflowStep {
	title: string;
	text: string;
	/** `module/view` where the step is done, named by the module that owns the data. */
	view?: string;
	/** Other screens of the same step, e.g. the list behind a board. */
	also?: string[];
	/** Only a link: the guide does not show on that screen because it serves other work too. */
	linkOnly?: boolean;
}

export interface Workflow {
	key: string;
	title: string;
	/** When it is needed or what it results in. */
	summary: string;
	/** Institution types that have this work (empty = all). */
	units?: InstitutionCategory[];
	steps: WorkflowStep[];
}

const SCHOOLS: InstitutionCategory[] = [
	"FORMAL",
	"PESANTREN",
	"DINIYAH",
	"NON_FORMAL",
];
const CAMPUS: InstitutionCategory[] = ["HIGHER_ED"];

export const WORKFLOWS: Workflow[] = [
	// --- akademik
	{
		key: "semester-setup",
		title: "Menyiapkan semester baru",
		summary: "Dikerjakan sebelum hari pertama sekolah, sekali tiap semester.",
		units: ["FORMAL", "PESANTREN", "DINIYAH"],
		steps: [
			{
				title: "Buat tahun ajaran",
				text: "Isi nama serta tanggal mulai dan selesai. Lewati bila tahun ajarannya sudah ada.",
				view: "academic/tahun-ajaran",
				also: ["academic/pengaturan"],
			},
			{
				title: "Buat semester, lalu aktifkan",
				text: "Tanggal semester harus di dalam rentang tahun ajaran. Tekan Aktifkan semester; semester lama berhenti aktif dan tahun ajarannya ikut aktif.",
				view: "academic/periode",
			},
			{
				title: "Lengkapi mata pelajaran",
				text: "Ambil dari katalog Kurikulum Merdeka atau K13, atau tambah mapel sendiri. Mapel semester lalu tetap bisa dipakai.",
				view: "academic/katalog-mapel",
				also: ["academic/mapel"],
			},
			{
				title: "Buat rombel",
				text: "Rombel berlaku untuk satu semester. Pilih semester baru, tingkat, dan wali kelasnya.",
				view: "academic/rombel",
			},
			{
				title: "Masukkan siswa ke rombel",
				text: "Tekan Atur anggota pada rombel. Hanya anggota rombel yang bisa dinilai dan diterbitkan rapornya.",
				view: "academic/rombel",
			},
			{
				title: "Atur jam pelajaran",
				text: "Isi jam mulai dan selesai tiap hari di tab Jam pelajaran. Jadwal tidak bisa diisi otomatis sebelum bagian ini ada.",
				view: "academic/jam-pelajaran",
			},
			{
				title: "Tentukan guru tiap mapel",
				text: "Di tab Guru & jam mengajar, pilih guru dan jumlah jam per pekan untuk setiap rombel.",
				view: "academic/jadwal-pekanan",
				also: ["academic/penugasan"],
			},
			{
				title: "Susun jadwal",
				text: "Tekan Isi otomatis atau letakkan mapel satu per satu. Jadwal guru atau rombel yang bentrok ditolak.",
				view: "academic/jadwal-pekanan",
				also: ["academic/jadwal"],
			},
		],
	},
	{
		key: "report-cards",
		title: "Dari penilaian sampai rapor tercetak",
		summary:
			"Dikerjakan selama semester berjalan dan ditutup saat pembagian rapor.",
		units: SCHOOLS,
		steps: [
			{
				title: "Pastikan rombel dan anggotanya benar",
				text: "Rapor diambil dari rombel pada semester itu. Siswa yang belum menjadi anggota tidak muncul di daftar terbit.",
				view: "academic/rombel",
				linkOnly: true,
			},
			{
				title: "Buat komponen penilaian",
				text: "Tiap mapel di tiap rombel butuh komponen, misalnya sumatif akhir, beserta bobotnya. Formatif berbobot 0 dan tidak masuk nilai rapor.",
				view: "academic/komponen",
				also: ["academic/penilaian"],
			},
			{
				title: "Isi nilai siswa",
				text: "Isi nilai per komponen. Periksa hasilnya di Buku nilai sebelum rapor diterbitkan.",
				view: "academic/nilai",
				also: ["academic/buku-nilai"],
			},
			{
				title: "Isi kokurikuler",
				text: "Tunjuk koordinator tiap rombel lewat tombol Ubah di menu Rombel. Koordinator lalu menekan Isi kokurikuler. Lewati bila sekolah tidak mencantumkannya di rapor.",
				view: "academic/kokurikuler",
			},
			{
				title: "Tentukan pembina dan peserta ekstrakurikuler",
				text: "Isi data ekstrakurikuler beserta pembinanya. Pembina lalu menekan Pilih peserta.",
				view: "student_affairs/ekskul",
				linkOnly: true,
			},
			{
				title: "Isi nilai ekstrakurikuler",
				text: "Pembina menekan Isi nilai ekskul. Hanya peserta yang muncul. Lewati bila sekolah tidak mencantumkannya di rapor.",
				view: "academic/nilai-ekskul",
			},
			{
				title: "Terbitkan rapor",
				text: "Tekan Terbitkan per kelas, pilih rombel, isi nama kepala lembaga, lalu periksa siswa yang tercentang. Siswa tanpa nilai tidak ikut tercentang.",
				view: "academic/rapor",
			},
			{
				title: "Cetak rapor",
				text: "Sekolah mencetak dari halaman detail rapor. Siswa dan wali mencetak sendiri lewat menu Rapor di portal.",
				view: "academic/rapor",
			},
			{
				title: "Perbaiki bila ada yang salah",
				text: "Tekan Tarik kembali supaya rapor hilang dari portal, betulkan nilainya, lalu terbitkan lagi. Nilai yang diubah tanpa menarik rapor langsung terlihat di portal.",
				view: "academic/rapor",
			},
		],
	},
	{
		key: "promotion",
		title: "Kenaikan kelas dan kelulusan",
		summary:
			"Dikerjakan di akhir tahun ajaran, setelah rapor semester genap terbit.",
		units: SCHOOLS,
		steps: [
			{
				title: "Terbitkan rapor semester genap",
				text: "Nilai yang sudah lengkap menjadi dasar rapat kenaikan kelas.",
				view: "academic/rapor",
				linkOnly: true,
			},
			{
				title: "Siapkan tahun ajaran dan semester baru",
				text: "Buat keduanya dulu, karena rombel baru harus menempel pada semester baru.",
				view: "academic/periode",
				linkOnly: true,
			},
			{
				title: "Buat rombel tingkat berikutnya",
				text: "Nama rombelnya dipakai sebagai tujuan siswa yang naik kelas.",
				view: "academic/rombel",
				linkOnly: true,
			},
			{
				title: "Buat proses dan isi pesertanya",
				text: "Tambah proses kenaikan atau kelulusan, lalu tekan Isi peserta. Rata-rata nilai, kehadiran, dan usulan naik atau tinggal terisi sendiri.",
				view: "academic/kenaikan",
			},
			{
				title: "Catat keputusan rapat",
				text: "Buka prosesnya, ubah siswa yang keputusannya berbeda, lalu tekan Putuskan sisanya untuk siswa lain. Isi juga tanggal rapat dan nomor berita acaranya.",
				view: "academic/kenaikan",
			},
			{
				title: "Terapkan ke data siswa",
				text: "Tekan Terapkan. Siswa yang naik masuk ke rombel barunya dan yang lulus berubah status menjadi Lulus.",
				view: "academic/kenaikan",
			},
		],
	},
	{
		key: "admission",
		title: "Penerimaan peserta didik baru",
		summary:
			"Dari membuka pendaftaran sampai pendaftar masuk data peserta didik.",
		units: ["FORMAL", "PESANTREN", "DINIYAH", "HIGHER_ED"],
		steps: [
			{
				title: "Buat gelombang",
				text: "Isi tahun ajaran masuk, tanggal buka, tanggal tutup, kuota, dan biaya formulir.",
				view: "students/ppdb-gelombang",
			},
			{
				title: "Buka pendaftaran",
				text: "Tekan Buka atau tutup pendaftaran. Gelombang yang tanggal tutupnya sudah lewat tidak bisa dibuka.",
				view: "students/ppdb-gelombang",
			},
			{
				title: "Bagikan alamat formulir",
				text: "Tekan Salin alamat di atas daftar gelombang, lalu kirim ke calon peserta didik atau orang tuanya. Formulir juga ada di menu Pendaftaran pada halaman depan alamat ini.",
				view: "students/ppdb-gelombang",
				linkOnly: true,
			},
			{
				title: "Periksa berkas dan catat hasil tes",
				text: "Ubah status pendaftar menjadi Data diperiksa, lalu Sudah tes. Pendaftar yang punya akun dikabari setiap statusnya berubah.",
				view: "students/ppdb-pendaftar",
			},
			{
				title: "Putuskan diterima atau ditolak",
				text: "Ubah statusnya menjadi Diterima atau Ditolak.",
				view: "students/ppdb-pendaftar",
			},
			{
				title: "Jadikan peserta didik",
				text: "Tekan Jadikan peserta didik pada pendaftar yang diterima. Kelas, NIS, dan NISN boleh diisi sekarang atau nanti.",
				view: "students/ppdb-pendaftar",
			},
		],
	},
	{
		key: "student-transfer",
		title: "Mutasi siswa",
		summary: "Pindah antar lembaga atau ke sekolah lain.",
		steps: [
			{
				title: "Ajukan mutasi",
				text: "Pilih siswa, jenis mutasi, lembaga atau sekolah tujuan, dan tanggal berlakunya. Lampirkan surat pindah bila ada.",
				view: "students/mutasi",
				also: ["students/pindah-lembaga"],
			},
			{
				title: "Putuskan",
				text: "Tekan Ubah status mutasi, lalu pilih disetujui atau ditolak.",
				view: "students/mutasi",
			},
			{
				title: "Selesaikan",
				text: "Setelah urusan administrasinya tuntas, ubah statusnya menjadi selesai.",
				view: "students/mutasi",
			},
		],
	},
	{
		key: "teaching-module",
		title: "Modul ajar sampai dipakai di kelas",
		summary:
			"Guru menyusun, pimpinan menyetujui, lalu modul terbit di kelas daring.",
		steps: [
			{
				title: "Susun modul ajar",
				text: "Selama masih draf, isinya bebas diubah.",
				view: "teaching_modules/modul",
			},
			{
				title: "Ajukan",
				text: "Tekan Ajukan modul. Modul yang sudah diajukan terkunci sampai dikembalikan ke draf.",
				view: "teaching_modules/modul",
			},
			{
				title: "Setujui atau kembalikan",
				text: "Pemeriksa menekan Setujui modul, atau Kembalikan ke draf bila masih perlu perbaikan.",
				view: "teaching_modules/modul",
			},
			{
				title: "Terbitkan ke kelas daring",
				text: "Tekan Terbitkan modul dan pilih kelasnya. Mapel kelas harus sama dengan mapel modul.",
				view: "teaching_modules/modul",
			},
		],
	},
	{
		key: "online-class",
		title: "Menjalankan kelas daring",
		summary: "Dari membuat kelas sampai tugas dinilai.",
		steps: [
			{
				title: "Buat kelas",
				text: "Pilih rombel dan mata pelajarannya.",
				view: "elearning/kelas",
			},
			{
				title: "Daftarkan siswa",
				text: "Tekan Daftarkan siswa pada kelas tersebut.",
				view: "elearning/kelas",
			},
			{
				title: "Isi materi dan tugas",
				text: "Buka detail kelas, lalu tambah lewat tab Materi, Tugas, atau Kuis.",
				view: "elearning/kelas",
				also: ["elearning/tugas"],
			},
			{
				title: "Nilai tugas yang masuk",
				text: "Tekan Beri nilai pada setiap pengumpulan.",
				view: "elearning/pengumpulan",
			},
		],
	},
	{
		key: "exam",
		title: "Menyelenggarakan ujian CBT",
		summary: "Dari bank soal sampai nilai dan berita acara.",
		steps: [
			{
				title: "Isi bank soal",
				text: "Buat bank soal, lalu tekan Tambah soal. Soal tidak bisa diubah selama ujian yang memakainya berlangsung.",
				view: "cbt/bank-soal",
			},
			{
				title: "Buat ujian",
				text: "Pilih bank soal, waktu mulai, dan lama pengerjaan. Catat token ujiannya.",
				view: "cbt/ujian",
			},
			{
				title: "Tambah sesi untuk setiap rombel",
				text: "Tekan Tambah sesi ujian. Hanya anggota rombel itu yang bisa mengikuti sesinya.",
				view: "cbt/ujian",
			},
			{
				title: "Buka sesi saat ujian mulai",
				text: "Tekan Ubah status sesi menjadi dibuka, lalu bacakan token kepada peserta.",
				view: "cbt/sesi",
			},
			{
				title: "Tutup sesi dan buat berita acara",
				text: "Setelah waktu habis, ubah status sesi menjadi ditutup dan tekan Buat berita acara.",
				view: "cbt/sesi",
			},
			{
				title: "Nilai jawaban esai",
				text: "Soal pilihan dinilai otomatis. Buka hasil yang berstatus Menunggu nilai guru untuk menilai esainya.",
				view: "cbt/percobaan",
			},
		],
	},
	// --- perguruan tinggi
	{
		key: "campus-semester",
		title: "Menyiapkan semester kuliah",
		summary: "Dikerjakan sebelum mahasiswa mengisi KRS.",
		units: CAMPUS,
		steps: [
			{
				title: "Buat tahun akademik",
				text: "Isi nama serta tanggal mulai dan selesai. Lewati bila sudah ada.",
				view: "academic/tahun-ajaran",
				also: ["academic/pengaturan"],
			},
			{
				title: "Buat semester, lalu aktifkan",
				text: "Tanggalnya harus di dalam rentang tahun akademik. Tekan Aktifkan semester.",
				view: "academic/periode",
			},
			{
				title: "Lengkapi fakultas dan program studi",
				text: "Cukup sekali di awal. Buat fakultas dulu, kemudian program studinya.",
				view: "academic/prodi",
				also: ["academic/fakultas"],
			},
			{
				title: "Lengkapi mata kuliah",
				text: "Isi kode, nama, SKS, dan program studi pemiliknya.",
				view: "academic/mata-kuliah",
			},
			{
				title: "Buka kelas kuliah",
				text: "Tentukan dosen, hari, jam, ruang, dan kapasitas untuk semester ini. Jadwal yang bentrok ditolak.",
				view: "academic/kelas-kuliah",
			},
			{
				title: "Tetapkan dosen PA",
				text: "Tekan Atur bimbingan pada dosennya, lalu centang mahasiswanya. KRS hanya disetujui dosen PA atau ketua program studi.",
				view: "students/dosen-pa",
			},
			{
				title: "Catat mata kuliah yang sudah lulus",
				text: "Hanya untuk mahasiswa yang sudah kuliah sebelum kampus memakai Edutren, pindahan, atau RPL. Bisa lewat Impor Excel.",
				view: "academic/mk-lulus",
			},
		],
	},
	{
		key: "study-plan",
		title: "Dari KRS sampai KHS",
		summary: "Berjalan sepanjang satu semester kuliah.",
		units: CAMPUS,
		steps: [
			{
				title: "Buat KRS dan pilih kelasnya",
				text: "Tekan Pilih kelas pada KRS mahasiswa. Paling banyak 24 SKS, atau 21 bila IPS terakhir di bawah 3,00. Kelas yang jamnya bentrok atau prasyaratnya belum lulus tidak bisa dipilih.",
				view: "academic/krs",
			},
			{
				title: "Ajukan ke dosen PA",
				text: "Tekan Ubah status KRS, lalu pilih diajukan.",
				view: "academic/krs",
			},
			{
				title: "Dosen PA menyetujui atau menolak",
				text: "Hanya dosen PA mahasiswa itu atau ketua program studinya. KRS yang disetujui terkunci dan mahasiswanya masuk daftar nilai kelas. KRS yang ditolak diperbaiki, lalu diajukan lagi.",
				view: "academic/krs",
			},
			{
				title: "Isi nilai mata kuliah",
				text: "Dosen pengampu menekan Isi nilai pada kelasnya, lalu Kunci nilai setelah lengkap. Nilai final hanya berubah lewat Revisi nilai.",
				view: "academic/kelas-kuliah",
				also: ["academic/nilai-mk"],
			},
			{
				title: "Periksa KHS",
				text: "SKS, IPS, dan IPK dihitung sendiri dari nilai yang sudah dikunci.",
				view: "academic/khs",
				also: ["academic/status-semester"],
			},
		],
	},
	{
		key: "graduation",
		title: "Tugas akhir, yudisium, dan wisuda",
		summary: "Yudisium hanya bisa dicatat bila tugas akhirnya sudah lulus.",
		units: CAMPUS,
		steps: [
			{
				title: "Daftarkan tugas akhir",
				text: "Isi judul dan pembimbing. Satu mahasiswa punya satu tugas akhir.",
				view: "academic/tugas-akhir",
			},
			{
				title: "Pindahkan tahapnya",
				text: "Tekan Pindahkan tahap: proposal, seminar, sidang, revisi, lalu lulus.",
				view: "academic/tugas-akhir",
			},
			{
				title: "Catat yudisium",
				text: "Isi IPK, tanggal lulus, nomor ijazah, dan SKPI.",
				view: "academic/yudisium",
			},
			{
				title: "Tentukan wisudanya",
				text: "Buat acara wisuda, lalu pilih acara itu pada data yudisium mahasiswa.",
				view: "academic/wisuda",
			},
		],
	},
	{
		key: "field-service",
		title: "Pelaksanaan KKN",
		summary: "Dari angkatan sampai log harian kelompok.",
		units: CAMPUS,
		steps: [
			{
				title: "Buat angkatan KKN",
				text: "Isi nama serta tanggal mulai dan selesai.",
				view: "academic/kkn",
			},
			{
				title: "Bentuk kelompok",
				text: "Tentukan desa dan dosen pembimbing lapangan tiap kelompok.",
				view: "academic/kkn-kelompok",
			},
			{
				title: "Isi log harian",
				text: "Buka detail kelompok, lalu tambah di tab Log harian. Satu log untuk satu tanggal.",
				view: "academic/kkn-kelompok",
			},
		],
	},
	{
		key: "research-grant",
		title: "Hibah penelitian",
		summary: "Dari usulan sampai luaran tercatat.",
		steps: [
			{
				title: "Catat usulan",
				text: "Usulan baru berstatus diusulkan.",
				view: "lppm_activities/hibah",
			},
			{
				title: "Tinjau dan putuskan",
				text: "Tekan Ubah status hibah: ditinjau, lalu disetujui atau ditolak.",
				view: "lppm_activities/hibah",
			},
			{
				title: "Kontrak dan monev",
				text: "Pindahkan ke tahap kontrak, kemudian monev selama penelitian berjalan.",
				view: "lppm_activities/hibah",
			},
			{
				title: "Catat luaran, lalu tutup hibah",
				text: "Masukkan publikasi atau HKI yang dihasilkan sebelum hibahnya ditutup.",
				view: "lppm_activities/luaran",
			},
		],
	},
	{
		key: "journal-article",
		title: "Naskah jurnal sampai terbit",
		summary: "Naskah harus ditempatkan pada terbitan sebelum bisa diterbitkan.",
		steps: [
			{
				title: "Siapkan jurnal dan terbitan",
				text: "Buat jurnalnya sekali, lalu buat terbitan untuk tiap volume dan nomor.",
				view: "journal/terbitan",
				also: ["journal/jurnal"],
			},
			{
				title: "Terima naskah",
				text: "Catat judul, abstrak, dan penulis.",
				view: "journal/naskah",
				also: ["journal/naskah-papan"],
			},
			{
				title: "Tugaskan reviewer",
				text: "Tekan Tugaskan reviewer, lalu isi nama dan batas waktunya.",
				view: "journal/naskah",
			},
			{
				title: "Catat hasil tinjauan",
				text: "Buka tab Review di detail naskah, lalu tekan Isi hasil tinjauan.",
				view: "journal/naskah",
			},
			{
				title: "Putuskan dan terbitkan",
				text: "Tekan Ubah status naskah. Pilih terbitannya dulu sebelum mengubah status menjadi terbit.",
				view: "journal/naskah",
			},
		],
	},
	{
		key: "internal-audit",
		title: "Audit mutu internal (AMI)",
		summary: "Dari jadwal audit sampai rapat tinjauan manajemen.",
		steps: [
			{
				title: "Rencanakan siklus",
				text: "Buat siklus AMI. Ubah statusnya menjadi berjalan saat audit dimulai.",
				view: "quality_assurance/ami",
			},
			{
				title: "Catat temuan",
				text: "Tambahkan setiap temuan lewat tab Temuan di detail siklus.",
				view: "quality_assurance/temuan",
			},
			{
				title: "Tetapkan tindakan koreksi",
				text: "Tekan Tambah tindakan koreksi pada temuan, lengkap dengan buktinya.",
				view: "quality_assurance/temuan",
			},
			{
				title: "Verifikasi, lalu tutup temuan",
				text: "Auditor menekan Verifikasi di tab PTK, kemudian status temuannya ditutup.",
				view: "quality_assurance/temuan",
			},
			{
				title: "Catat RTM dan tutup siklus",
				text: "Isi hasil rapat tinjauan manajemen, lalu ubah status siklus menjadi ditutup.",
				view: "quality_assurance/rtm",
			},
		],
	},
	{
		key: "neo-feeder",
		title: "Mengirim data ke Neo Feeder",
		summary: "Data dikirim lewat bridge yang diatur sekali di awal.",
		steps: [
			{
				title: "Atur bridge",
				text: "Buat satu konfigurasi untuk tiap jenis data, lalu isi alamat dan token bridge.",
				view: "pddikti_connector/konfigurasi",
			},
			{
				title: "Siapkan datanya",
				text: "Tekan Kirim data, lalu tempel baris dari lembar kerja. Baris pertama harus berisi nama kolom.",
				view: "pddikti_connector/konfigurasi",
			},
			{
				title: "Periksa kesalahan",
				text: "Buka job yang terbentuk dan lihat baris yang belum lolos pemeriksaan.",
				view: "pddikti_connector/job",
				also: ["pddikti_connector/sinkronisasi"],
			},
			{
				title: "Kirim",
				text: "Tekan Kirim ke Neo Feeder. Job yang gagal bisa dikirim ulang.",
				view: "pddikti_connector/job",
			},
		],
	},
	// --- kursus, PKL
	{
		key: "course-batch",
		title: "Angkatan kursus sampai sertifikat",
		summary: "Dari menyiapkan program sampai peserta menerima sertifikat.",
		steps: [
			{
				title: "Siapkan program dan unit kompetensi",
				text: "Cukup sekali. Unit kompetensi menjadi acuan penilaian peserta.",
				view: "courses/program",
				also: ["courses/unit-kompetensi"],
			},
			{
				title: "Buka angkatan",
				text: "Pilih program, instruktur, dan tanggal pelaksanaannya.",
				view: "courses/angkatan",
				also: ["courses/papan"],
			},
			{
				title: "Daftarkan peserta",
				text: "Masukkan peserta ke angkatan tersebut.",
				view: "courses/peserta",
			},
			{
				title: "Isi presensi dan jurnal",
				text: "Buat sesi untuk setiap pertemuan, lalu tekan Isi presensi.",
				view: "courses/sesi",
			},
			{
				title: "Nilai kompetensi",
				text: "Isi nilai tiap unit. Hasil kompeten atau belum dihitung dari nilainya.",
				view: "courses/penilaian",
				also: ["courses/rekap-kompetensi"],
			},
			{
				title: "Terbitkan sertifikat",
				text: "Periksa rekap kompetensinya dulu. Sertifikat tidak menunggu semua unit dinilai.",
				view: "courses/sertifikat",
			},
		],
	},
	{
		key: "internship",
		title: "Praktik kerja lapangan (PKL)",
		summary: "Dari kerja sama mitra sampai jurnal harian siswa.",
		steps: [
			{
				title: "Daftarkan mitra",
				text: "Catat perusahaan atau instansi tempat PKL.",
				view: "industry/mitra",
			},
			{
				title: "Tempatkan siswa",
				text: "Pilih siswa, mitra, pembimbing lapangan, serta tanggal mulai dan selesai.",
				view: "industry/pkl",
			},
			{
				title: "Isi jurnal harian",
				text: "Tekan Catat jurnal pada penempatan siswa.",
				view: "industry/pkl",
				also: ["industry/jurnal-pkl"],
			},
		],
	},
	// --- kesiswaan
	{
		key: "conduct",
		title: "Menangani pelanggaran siswa",
		summary: "Dari catatan pertama sampai pembinaan selesai.",
		steps: [
			{
				title: "Catat pelanggaran",
				text: "Pilih siswa, kategori, dan poinnya. Wali yang punya akun aktif langsung dikabari.",
				view: "discipline/poin",
			},
			{
				title: "Tangani",
				text: "Tekan Ubah penanganan untuk mengisi sanksi dan statusnya.",
				view: "discipline/poin",
			},
			{
				title: "Rujuk ke BK bila perlu",
				text: "Tekan Rujuk ke BK. Sesi konseling dibuat otomatis dan catatannya berstatus Diproses. Modul BK harus aktif.",
				view: "discipline/poin",
			},
			{
				title: "Terbitkan surat peringatan",
				text: "Buat SP1, SP2, atau SP3 sesuai aturan lembaga. Surat tidak terbit otomatis dari jumlah poin.",
				view: "discipline/sp",
			},
			{
				title: "Tutup catatan",
				text: "Kembali ke catatan poin dan ubah statusnya menjadi selesai.",
				view: "discipline/poin",
			},
		],
	},
	{
		key: "counseling-case",
		title: "Menangani kasus konseling",
		summary: "Dari permintaan sampai tindak lanjut selesai.",
		steps: [
			{
				title: "Terima permintaan",
				text: "Permintaan siswa dan wali dari portal masuk ke sini.",
				view: "counseling/permintaan",
			},
			{
				title: "Buka kasus",
				text: "Pilih siswa dan konselornya. Hanya konselor dan pemegang akses sementara yang bisa membacanya.",
				view: "counseling/kasus",
			},
			{
				title: "Jadwalkan dan catat sesi",
				text: "Tekan Ubah status sesi menjadi dijadwalkan, kemudian selesai setelah pertemuan.",
				view: "counseling/sesi",
			},
			{
				title: "Tindak lanjuti",
				text: "Buat kontrak perilaku, panggil orang tua, atau kunjungi rumah sesuai kebutuhan.",
				view: "counseling/kontrak",
				also: ["counseling/panggilan", "counseling/kunjungan-rumah"],
			},
			{
				title: "Alih tangankan bila perlu",
				text: "Catat pihak yang dirujuk. Hasil rujukan wajib diisi sebelum rujukan ditutup.",
				view: "counseling/rujukan",
			},
		],
	},
	{
		key: "election",
		title: "Menyelenggarakan pemilihan (e-vote)",
		summary: "Dari daftar pemilih sampai hasil diumumkan.",
		steps: [
			{
				title: "Buat pemilihan",
				text: "Isi calon dan waktunya. Selama masih draf, siswa belum bisa memilih.",
				view: "evote/pemilihan",
			},
			{
				title: "Susun daftar pemilih",
				text: "Tekan Tambah pemilih. Siswa yang tidak terdaftar tidak bisa memilih.",
				view: "evote/pemilihan",
			},
			{
				title: "Buka pemungutan suara",
				text: "Ubah status pemilihan menjadi dibuka. Siswa memilih satu kali lewat portal.",
				view: "evote/pemilihan",
			},
			{
				title: "Tutup, lalu umumkan",
				text: "Hasil baru bisa dibaca setelah pemilihan ditutup.",
				view: "evote/pemilihan",
			},
		],
	},
	// --- asrama
	{
		key: "dormitory",
		title: "Menempatkan santri di asrama",
		summary: "Dari menyiapkan asrama sampai santri keluar.",
		steps: [
			{
				title: "Siapkan asrama",
				text: "Catat nama dan kapasitasnya.",
				view: "boarding/asrama",
				also: ["boarding/hunian"],
			},
			{
				title: "Tempatkan santri",
				text: "Pilih santri dan asramanya.",
				view: "boarding/penempatan",
			},
			{
				title: "Catat saat keluar",
				text: "Tekan Check-out asrama pada penempatan yang masih aktif.",
				view: "boarding/penempatan",
			},
		],
	},
	{
		key: "leave-permit",
		title: "Izin keluar dan pulang santri",
		summary: "Dari permohonan sampai santri kembali ke asrama.",
		steps: [
			{
				title: "Catat permohonan",
				text: "Isi santri, keperluan, dan waktunya. Permohonan wali dari portal juga masuk ke daftar ini.",
				view: "boarding/izin",
			},
			{
				title: "Putuskan",
				text: "Tekan Putuskan izin. Izin yang disetujui punya kode QR di halaman detailnya.",
				view: "boarding/izin",
			},
			{
				title: "Catat kepulangan",
				text: "Tekan Sudah kembali saat santri tiba di asrama.",
				view: "boarding/izin",
			},
		],
	},
	// --- keuangan
	{
		key: "billing",
		title: "Dari tagihan sampai kuitansi",
		summary: "Untuk SPP, uang gedung, syahriah, UKT, dan tagihan lain.",
		steps: [
			{
				title: "Buat item tagihan",
				text: "Tentukan nominal, sasaran siswa, dan jadwal terbitnya. Untuk satu siswa saja, langsung pakai Buat tagihan di menu Tagihan.",
				view: "invoicing/tagihan-massal",
			},
			{
				title: "Terbitkan",
				text: "Tagihan terbit sesuai jadwal item. Untuk siswa yang belum tertagih, tekan Terbitkan tagihan.",
				view: "invoicing/tagihan-massal",
			},
			{
				title: "Catat pembayaran",
				text: "Tekan Catat pembayaran pada tagihan. Bisa dicicil, dari dompet siswa, atau sebagian dari dompet dan sisanya tunai.",
				view: "invoicing/tagihan",
			},
			{
				title: "Cetak kuitansi",
				text: "Kuitansi bisa dicetak begitu ada pembayaran. Wali juga bisa mengunduhnya dari portal.",
				view: "invoicing/tagihan",
				also: ["invoicing/pembayaran"],
			},
			{
				title: "Koreksi bila salah",
				text: "Tekan Batalkan tagihan bila belum dibayar, atau Koreksi (credit note) bila sudah. Keduanya berlaku setelah disetujui.",
				view: "invoicing/tagihan",
				also: ["invoicing/penyesuaian"],
			},
		],
	},
	{
		key: "installment",
		title: "Cicilan tunggakan",
		summary: "Membagi satu jumlah menjadi angsuran bulanan.",
		steps: [
			{
				title: "Buat rencana cicilan",
				text: "Untuk mencicil tagihan, buka tagihannya lalu tekan Buat rencana cicilan. Cicilan lain dibuat di sini. Jadwalnya dibuat otomatis.",
				view: "installments/rencana",
			},
			{
				title: "Catat setiap pembayaran",
				text: "Tekan Catat bayar angsuran. Angsuran sebuah tagihan ikut mengurangi tagihannya. Rencana selesai sendiri saat semua angsuran lunas.",
				view: "installments/angsuran",
			},
		],
	},
	{
		key: "expense-claim",
		title: "Klaim biaya",
		summary: "Pegawai mengajukan, pimpinan menyetujui, bendahara membayar.",
		steps: [
			{
				title: "Ajukan klaim",
				text: "Isi jumlah dan lampirkan foto nota. Klaim dicatat atas nama akun yang sedang dipakai.",
				view: "expenses/klaim",
			},
			{
				title: "Tunggu persetujuan",
				text: "Klaim otomatis masuk ke kotak masuk penyetuju. Setelah diputuskan, klaim tidak bisa diubah.",
				view: "approvals/kotak-masuk",
				linkOnly: true,
			},
			{
				title: "Bayar",
				text: "Tekan Bayar klaim pada klaim yang disetujui, atau biarkan ikut dibayar lewat slip gaji.",
				view: "expenses/klaim",
			},
		],
	},
	{
		key: "payroll",
		title: "Penggajian bulanan",
		summary:
			"Dikerjakan setiap bulan. Setelah diposting, gaji tidak bisa diubah.",
		steps: [
			{
				title: "Periksa tarif",
				text: "Honor per jam, BPJS, dan tabel TER harus sudah ada untuk periode itu. Tanpa tarif, slip tidak bisa dihitung.",
				view: "payroll/tarif",
			},
			{
				title: "Buka periode",
				text: "Buat periode untuk bulan yang akan dibayar.",
				view: "payroll/periode",
			},
			{
				title: "Hitung gaji",
				text: "Tekan Hitung gaji. Slip dibuat untuk semua pegawai aktif yang belum punya slip di periode ini.",
				view: "payroll/periode",
			},
			{
				title: "Periksa slip",
				text: "Buka detail periode. Tekan Ubah slip bila gaji pokok atau jam mengajarnya belum tepat.",
				view: "payroll/periode",
				also: ["payroll/slip"],
			},
			{
				title: "Posting gaji",
				text: "Semua slip terkunci dan jurnal gaji dibuat. Langkah ini tidak bisa dibatalkan.",
				view: "payroll/periode",
			},
		],
	},
	// --- toko
	{
		key: "cash-shift",
		title: "Shift kasir",
		summary: "Dikerjakan setiap hari toko buka.",
		steps: [
			{
				title: "Buka shift",
				text: "Hitung dan isi uang awal di laci.",
				view: "pos/shift",
			},
			{
				title: "Layani penjualan",
				text: "Pembatalan penjualan dikirim ke admin. Stok dan saldo kembali setelah disetujui.",
				view: "pos/kasir",
			},
			{
				title: "Tutup shift",
				text: "Tekan Tutup shift, lalu hitung uang di laci.",
				view: "pos/shift",
			},
			{
				title: "Setor uang",
				text: "Tekan Catat setoran. Kurangi jumlahnya bila sebagian ditinggal untuk kembalian.",
				view: "pos/shift",
			},
			{
				title: "Verifikasi",
				text: "Pengelola toko atau bendahara memeriksa uangnya. Kasir shift itu tidak bisa memverifikasi sendiri.",
				view: "pos/shift",
			},
		],
	},
	{
		key: "restock",
		title: "Pembelian barang toko",
		summary: "Stok bertambah saat barang diterima, bukan saat dipesan.",
		steps: [
			{
				title: "Buat pembelian",
				text: "Pilih pemasok, lalu isi barang, jumlah, dan harga belinya.",
				view: "pos/pembelian",
			},
			{
				title: "Tandai dipesan",
				text: "Lakukan setelah pesanan disampaikan ke pemasok. Daftar barangnya kemudian terkunci.",
				view: "pos/pembelian",
			},
			{
				title: "Terima barang",
				text: "Stok dan harga modal diperbarui. Langkah ini tidak bisa dibatalkan.",
				view: "pos/pembelian",
			},
			{
				title: "Catat lunas",
				text: "Tekan Catat lunas saat pemasok dibayar. Barang titipan dibayar lewat menu Utang titipan.",
				view: "pos/pembelian",
			},
		],
	},
	{
		key: "guardian-order",
		title: "Pesanan toko dari wali",
		summary: "Wali memesan lewat portal, petugas menyiapkan dan menyerahkan.",
		steps: [
			{
				title: "Isi produk",
				text: "Lengkapi harga dan stok supaya produk bisa dipesan.",
				view: "parent_shop/produk",
			},
			{
				title: "Siapkan pesanan",
				text: "Tekan Ubah status pesanan menjadi siap diambil.",
				view: "parent_shop/pesanan",
			},
			{
				title: "Serahkan",
				text: "Ubah statusnya menjadi diserahkan setelah barang diterima.",
				view: "parent_shop/pesanan",
			},
		],
	},
	// --- kepegawaian
	{
		key: "recruitment",
		title: "Dari pelamar sampai menjadi pegawai",
		summary: "Data pelamar langsung dipakai saat ia diterima.",
		steps: [
			{
				title: "Catat pelamar",
				text: "Tempat dan tanggal lahir, jenis kelamin, serta pendidikan terakhir wajib ada sebelum menjadi pegawai.",
				view: "recruitment/pelamar",
			},
			{
				title: "Pindahkan tahap",
				text: "Tekan Pindahkan tahap sesuai hasil seleksi: penyaringan, wawancara, penawaran, sampai diterima.",
				view: "recruitment/pelamar",
				also: ["recruitment/pipeline"],
			},
			{
				title: "Jadikan pegawai",
				text: "Tombolnya muncul pada pelamar yang sudah diterima.",
				view: "recruitment/pelamar",
			},
			{
				title: "Buat SK",
				text: "Buka data pegawainya, lalu tekan Catat Draf SK.",
				view: "employees/pegawai",
				linkOnly: true,
			},
		],
	},
	{
		key: "decree",
		title: "SK pegawai",
		summary: "Dari draf sampai SK terbit.",
		steps: [
			{
				title: "Catat draf SK",
				text: "Tekan Catat Draf SK. Nomor dan tanggal penetapan boleh dilengkapi nanti.",
				view: "employees/pegawai",
			},
			{
				title: "Tunggu persetujuan bila diminta",
				text: "Pada lembaga di bawah Yayasan, SK pengangkatan, promosi, dan pemberhentian selalu lewat persetujuan.",
				view: "approvals/kotak-masuk",
				linkOnly: true,
			},
			{
				title: "Terbitkan SK",
				text: "Buka detail pegawai di tab SK, lampirkan berkas, lengkapi nomor dan tanggal, lalu tekan Terbitkan.",
				view: "employees/pegawai",
			},
			{
				title: "Tetapkan jabatan",
				text: "Bila jabatannya merujuk SK, SK itu harus sudah terbit.",
				view: "employees/penugasan-jabatan",
			},
		],
	},
	{
		key: "leave",
		title: "Cuti pegawai",
		summary: "Dari permohonan sampai guru pengganti ditentukan.",
		steps: [
			{
				title: "Ajukan cuti",
				text: "Pilih jenis cuti, tanggal, dan alasannya. Cuti diajukan atas nama akun yang sedang dipakai.",
				view: "time_off/permohonan",
			},
			{
				title: "Putuskan",
				text: "Penyetuju menekan Putuskan di sini atau lewat Persetujuan masuk.",
				view: "time_off/permohonan",
			},
			{
				title: "Atur guru pengganti",
				text: "Bila yang cuti seorang guru, buka jadwalnya dan pilih Guru pengganti.",
				view: "academic/jadwal-pekanan",
				linkOnly: true,
			},
		],
	},
	{
		key: "appraisal",
		title: "Penilaian kinerja",
		summary: "Dikerjakan sekali untuk setiap siklus penilaian.",
		steps: [
			{
				title: "Buat siklus",
				text: "Isi nama dan rentang waktunya.",
				view: "appraisals/siklus",
			},
			{
				title: "Nilai setiap pegawai",
				text: "Isi skor 0 sampai 100. Satu pegawai punya satu penilaian dalam satu siklus.",
				view: "appraisals/penilaian",
			},
		],
	},
	// --- administrasi
	{
		key: "approval",
		title: "Cara kerja persetujuan",
		summary:
			"Dipakai klaim biaya, cuti, SK pegawai, koreksi tagihan, dan pembatalan penjualan.",
		steps: [
			{
				title: "Tentukan siapa yang menyetujui",
				text: "Atur langkahnya pada setiap kategori. Permintaan diperiksa berurutan dari langkah paling atas.",
				view: "approvals/kategori",
			},
			{
				title: "Permintaan masuk otomatis",
				text: "Permintaan dibuat saat pegawai mengajukan dari menu masing-masing, jadi tidak dibuat di sini.",
				view: "approvals/permintaan",
			},
			{
				title: "Putuskan",
				text: "Setujui, tolak, atau minta perbaikan. Permintaan yang diperbaiki mulai lagi dari langkah pertama.",
				view: "approvals/kotak-masuk",
			},
			{
				title: "Hasilnya diterapkan",
				text: "Setelah langkah terakhir setuju, status di menu asal berubah sendiri.",
			},
		],
	},
	{
		key: "outgoing-letter",
		title: "Surat keluar",
		summary: "Dari draf sampai surat bertanda tangan.",
		steps: [
			{
				title: "Tulis surat",
				text: "Mulai dari templat atau surat kosong. Surat hanya bisa diubah selama masih draf.",
				view: "letters/editor",
				also: ["letters/templat"],
			},
			{
				title: "Ajukan dan setujui",
				text: "Buka suratnya. Penulis menekan Ajukan di bagian Status dokumen, kemudian pimpinan menekan Setujui.",
				view: "letters/editor",
			},
			{
				title: "Minta tanda tangan",
				text: "Tekan Ajukan TTD. Bila penanda tangannya lebih dari satu, urutannya mengikuti tahap yang diatur.",
				view: "letters/editor",
			},
			{
				title: "Terbitkan dan cetak",
				text: "Buka surat dari daftar, tekan Terbitkan, lalu cetak atau unduh PDF. Penerima memeriksa keasliannya lewat kode QR.",
				view: "letters/surat",
			},
		],
	},
	{
		key: "incoming-letter",
		title: "Surat masuk dan disposisi",
		summary: "Dari surat diterima sampai tindak lanjutnya selesai.",
		steps: [
			{
				title: "Catat surat masuk",
				text: "Isi nomor agenda, pengirim, dan perihal, lalu unggah hasil pindainya.",
				view: "letters/surat-masuk",
			},
			{
				title: "Disposisikan",
				text: "Tentukan pegawai yang menindaklanjuti dan instruksinya. Bisa langsung diisi saat mencatat surat.",
				view: "letters/disposisi",
			},
			{
				title: "Tindak lanjuti",
				text: "Tekan Perbarui status menjadi Dibaca, lalu Selesai beserta tanggapannya.",
				view: "letters/disposisi",
			},
		],
	},
	{
		key: "letter-request",
		title: "Melayani ajuan surat",
		summary: "Untuk permohonan surat dari siswa, wali, dan guru.",
		steps: [
			{
				title: "Siapkan templat",
				text: "Hanya jenis surat yang boleh diajukan yang muncul di portal.",
				view: "letters/templat",
				linkOnly: true,
			},
			{
				title: "Terima ajuan",
				text: "Ajuan dari portal masuk otomatis. Permohonan langsung di loket dicatat dengan Catat ajuan.",
				view: "letters/ajuan",
			},
			{
				title: "Buat suratnya",
				text: "Ubah status ajuan menjadi sedang diproses, lalu tulis suratnya.",
				view: "letters/editor",
				linkOnly: true,
			},
			{
				title: "Jawab pemohon",
				text: "Tekan Jawab ajuan dan pilih Surat selesai atau Ditolak. Pesannya terlihat oleh pemohon.",
				view: "letters/ajuan",
			},
		],
	},
	{
		key: "signature",
		title: "Tanda tangan elektronik",
		summary: "Untuk PDF yang dibuat di luar Edutren.",
		steps: [
			{
				title: "Unggah PDF",
				text: "Tekan Ajukan tanda tangan, lalu pilih berkas PDF paling besar 5 MB.",
				view: "sign/dokumen",
			},
			{
				title: "Pilih penanda tangan dan urutannya",
				text: "Tahap berikutnya baru bisa menandatangani setelah tahap sebelumnya selesai.",
				view: "sign/dokumen",
			},
			{
				title: "Letakkan tanda tangan dan QR",
				text: "Geser kedua blok ke tempat yang sesuai di halaman, lalu kirim.",
				view: "sign/dokumen",
			},
			{
				title: "Tanda tangani",
				text: "Setiap penanda tangan membuka dokumen dengan akunnya sendiri. Bila satu orang menolak, prosesnya berhenti.",
				view: "sign/dokumen",
			},
		],
	},
	{
		key: "id-card",
		title: "Kartu identitas",
		summary: "Dari desain sampai kartu siap dipakai.",
		steps: [
			{
				title: "Siapkan desain",
				text: "Atur sisi depan dan belakang. Lewati bila memakai desain contoh bawaan.",
				view: "id_cards/desainer",
			},
			{
				title: "Terbitkan kartu",
				text: "Buka tab Terbitkan massal dari anggota, lalu pilih siswa atau pegawai. Kartu lama milik orang yang sama dicabut.",
				view: "id_cards/cetak-massal",
			},
			{
				title: "Cetak",
				text: "Pilih kartu di tab Kartu terbit, lalu tekan Cetak.",
				view: "id_cards/cetak-massal",
			},
			{
				title: "Cabut bila hilang",
				text: "Tekan Cabut kartu. Kartu itu tidak bisa dipakai lagi untuk presensi maupun dompet.",
				view: "id_cards/kartu",
			},
		],
	},
	{
		key: "website",
		title: "Menayangkan situs lembaga",
		summary: "Situs baru bisa tayang bila sudah ada satu halaman terbit.",
		steps: [
			{
				title: "Buat situs",
				text: "Tentukan nama dan alamatnya.",
				view: "website/situs",
			},
			{
				title: "Isi halaman",
				text: "Tambah halaman, susun bloknya, lalu ubah statusnya menjadi terbit.",
				view: "website/halaman",
			},
			{
				title: "Terbitkan situs",
				text: "Setelah tayang, situs memakai halaman yang sudah terbit saja.",
				view: "website/situs",
			},
			{
				title: "Pasang domain sendiri",
				text: "Opsional. Tambahkan domain, pasang catatan DNS yang diminta, lalu tunggu verifikasi.",
				view: "website/situs",
			},
		],
	},
	{
		key: "google-account",
		title: "Akun Google Workspace",
		summary: "Dari menghubungkan Google sampai akun bisa dipakai.",
		steps: [
			{
				title: "Hubungkan Google Workspace",
				text: "Cukup sekali. Siapkan kunci akun layanan dan email super admin.",
				view: "google_workspace/koneksi",
			},
			{
				title: "Terima pengajuan",
				text: "Siswa dan pegawai mengajukan alamat dari halaman Profil. Admin menyetujui atau menolaknya.",
				view: "google_workspace/pengajuan",
			},
			{
				title: "Kelola akun",
				text: "Akun yang sudah dibuat bisa ditangguhkan atau diaktifkan lagi. Pemiliknya mengambil kata sandi pertama di halaman Profil.",
				view: "google_workspace/akun",
			},
		],
	},
	{
		key: "repository",
		title: "Menyimpan karya ilmiah di repositori",
		summary: "Dari mencatat karya sampai bisa dibaca umum.",
		steps: [
			{
				title: "Catat karya",
				text: "Isi judul dan penulis, atau hubungkan dengan tugas akhir yang sudah ada.",
				view: "repository/karya",
			},
			{
				title: "Tambah berkas",
				text: "Tekan Tambah berkas untuk tiap bagian, lalu tentukan siapa yang boleh membukanya.",
				view: "repository/karya",
			},
			{
				title: "Terbitkan",
				text: "Tekan Ubah status karya menjadi terbit.",
				view: "repository/karya",
			},
		],
	},
];

/** The screen a step names, as registered by the module that owns the data. */
export function stepView(
	ref: string,
): { module: RegisteredModule; view: ViewConfig } | null {
	const [code, key] = ref.split("/");
	const module = moduleByCode(code);
	const view = module?.views.find((candidate) => candidate.key === key);
	return module && view ? { module, view } : null;
}

/** Name of a screen for its owner: the Rapor module shows Akademik's `rapor` as `report_cards/rapor`. */
function ownerRef(code: string, viewKey: string): string {
	return `${FACET_TABLES[code]?.host ?? code}/${viewKey}`;
}

export interface GuideStep {
	title: string;
	text: string;
	/** Done on the screen being read. */
	here: boolean;
	/** Where to go, only when this account may open it. */
	link: { href: string; label: string } | null;
	/** Why there is no link. */
	note: string | null;
}

export interface Guide {
	key: string;
	title: string;
	summary: string;
	steps: GuideStep[];
}

export type GuideContext = LiveNavInput & { foundationId?: string | null };

function guideStep(
	step: WorkflowStep,
	context: GuideContext,
	current: string | null,
): GuideStep | null {
	const { title, text } = step;
	if (!step.view) return { title, text, here: false, link: null, note: null };
	const target = stepView(step.view);
	if (
		!target ||
		!viewAllowedInContext(
			target.view,
			context.institutionCategory,
			context.scopeType,
		)
	)
		return null;
	const here =
		current !== null &&
		(step.view === current || (step.also ?? []).includes(current));
	const { view } = target;
	const facet = facetOfTable(view.table);
	const owner = facet ? moduleByCode(facet) : undefined;
	// The facet's own menu first; its parent still opens the same screen.
	const open = [owner, target.module].find(
		(module) =>
			module &&
			context.enabledModules.includes(module.code) &&
			openViews(context, module).some(({ key }) => key === view.key),
	);
	const module = owner ?? target.module;
	const note = foundationManagedInContext(
		view,
		context.scopeType,
		context.foundationId,
	)
		? "Diatur Yayasan. Lembaga tinggal memakainya."
		: open || here
			? null
			: context.enabledModules.includes(module.code)
				? "Dikerjakan petugas lain."
				: `Modul ${module.label} belum aktif.`;
	return {
		title,
		text,
		here,
		link:
			open && !here
				? {
						href: viewHref(open.code, view.key),
						label: liveViewLabel(view, context.institutionCategory),
					}
				: null,
		note,
	};
}

function guideOf(
	flow: Workflow,
	context: GuideContext,
	current: string | null,
): Guide | null {
	const category = context.institutionCategory?.toUpperCase();
	if (
		flow.units &&
		category &&
		context.scopeType !== "FOUNDATION" &&
		!flow.units.some((unit) => unit === category)
	)
		return null;
	const steps = flow.steps.flatMap(
		(step) => guideStep(step, context, current) ?? [],
	);
	return steps.length > 1
		? { key: flow.key, title: flow.title, summary: flow.summary, steps }
		: null;
}

const screensOf = (flow: Workflow): string[] =>
	flow.steps.flatMap((step) =>
		step.linkOnly || !step.view ? [] : [step.view, ...(step.also ?? [])],
	);

/** The work a screen is part of. */
export function guidesForView(
	code: string,
	viewKey: string,
	context: GuideContext,
): Guide[] {
	const current = ownerRef(code, viewKey);
	return WORKFLOWS.filter((flow) => screensOf(flow).includes(current)).flatMap(
		(flow) => guideOf(flow, context, current) ?? [],
	);
}

/** Which steps are done on this screen, e.g. "langkah 4 dan 5 dari 8". */
export function positionOf(guide: Guide): string {
	const here = guide.steps.flatMap((step, i) => (step.here ? [i + 1] : []));
	const total = guide.steps.length;
	return here.length
		? `langkah ${here.join(", ").replace(/, (\d+)$/, " dan $1")} dari ${total}`
		: `${total} langkah`;
}

/** The work done in a module, for its home page; without the work this account has no part in. */
export function guidesForModule(code: string, context: GuideContext): Guide[] {
	const own = new Set(
		moduleByCode(code)?.views.map((view) => ownerRef(code, view.key)),
	);
	return WORKFLOWS.filter((flow) => screensOf(flow).some((ref) => own.has(ref)))
		.flatMap((flow) => guideOf(flow, context, null) ?? [])
		.filter((guide) => guide.steps.some((step) => step.link));
}
