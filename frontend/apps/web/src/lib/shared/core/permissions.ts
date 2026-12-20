// Cerminan ROLE_GRANTS (backend/crates/edutren-core/src/permissions.rs) dan ROLE_SPECS
// (backend/crates/edutren-shared/src/roles.rs). Peran *_ADMIN memakai hak ADMIN dan
// token alias (BENDAHARA, KASIR, SDM, …) jatuh ke peran kanonik yang sama.
// Daftar `grants` dihasilkan oleh `tools/analysis/gen_role_grants.py`; uji
// `permissions.test.ts` menjaga paritas FE ↔ BE (K-53 P1-4).
import type { Permission } from "./types";

const ADMIN: Permission[] = [
	"MANAGE",
	"APPROVE",
	"FINANCE_READ",
	"FINANCE_WRITE",
	"HR_READ",
	"HR_WRITE",
	"ACADEMIC_READ",
	"ACADEMIC_WRITE",
	"COUNSELING_READ",
	"COUNSELING_WRITE",
	"CONTENT_PUBLISH",
	"SELF_SERVICE",
	"LETTER_PROCESS",
	"STORE_SELL",
	"STORE_MANAGE",
	"ASSET_MANAGE",
	"PAYROLL_POST",
];
const FINANCE: Permission[] = ["FINANCE_READ", "FINANCE_WRITE", "SELF_SERVICE"];
const HR: Permission[] = [
	"HR_READ",
	"HR_WRITE",
	"LETTER_PROCESS",
	"SELF_SERVICE",
];
const PRINCIPAL: Permission[] = [
	"APPROVE",
	"FINANCE_READ",
	"HR_READ",
	"ACADEMIC_READ",
	"ACADEMIC_WRITE",
	"LETTER_PROCESS",
	"SELF_SERVICE",
];
const COUNSELOR: Permission[] = [
	"COUNSELING_READ",
	"COUNSELING_WRITE",
	"ACADEMIC_READ",
	"SELF_SERVICE",
];
const TEACHER: Permission[] = [
	"ACADEMIC_READ",
	"ACADEMIC_WRITE",
	"SELF_SERVICE",
];
const HUMAS: Permission[] = ["CONTENT_PUBLISH", "SELF_SERVICE"];
const PORTAL: Permission[] = ["PORTAL_SELF", "SELF_SERVICE"];

export type FeatureAction = "view" | "create" | "edit" | "delete";

export interface RoleDef {
	code: string;
	label: string;
	/** Modul pemilik peran; null = peran inti (selalu tersedia). */
	module: string | null;
	grants: Permission[];
	area: "admin" | "guru" | "siswa" | "wali" | "publik";
	description: string;
	/** Tugas utama sehari-hari (ditampilkan di halaman Peran & izin). */
	duties?: string[];
	/** Modul yang tampil di menu; kosong = semua modul yang izinnya dimiliki. */
	modules?: string[];
	/** Tidak boleh dilakukan (batas tegas peran). */
	limits?: string[];
	/** Peran usulan, belum ada di ROLE_SPECS backend. */
	target?: boolean;
}

export const ROLES: RoleDef[] = [
	{
		code: "INSTITUTION_ADMIN",
		label: "Admin Lembaga",
		module: null,
		grants: [
			"MANAGE",
			"APPROVE",
			"FINANCE_READ",
			"FINANCE_WRITE",
			"HR_READ",
			"HR_WRITE",
			"ACADEMIC_READ",
			"ACADEMIC_WRITE",
			"COUNSELING_READ",
			"COUNSELING_WRITE",
			"CONTENT_PUBLISH",
			"SELF_SERVICE",
			"LETTER_PROCESS",
			"STORE_SELL",
			"STORE_MANAGE",
			"ASSET_MANAGE",
			"PAYROLL_POST",
		],
		area: "admin",
		description:
			"Mengelola seluruh modul, pengguna, dan pengaturan lembaga tempat ia ditugaskan.",
		duties: [
			"Mengundang pengguna dan memberi peran",
			"Mengaktifkan modul & pengaturan lembaga",
			"Menetapkan tahun ajaran dan semester aktif",
		],
	},
	{
		code: "FOUNDATION_ADMIN",
		label: "Admin Yayasan",
		module: null,
		grants: [
			"MANAGE",
			"APPROVE",
			"FINANCE_READ",
			"FINANCE_WRITE",
			"HR_READ",
			"HR_WRITE",
			"ACADEMIC_READ",
			"ACADEMIC_WRITE",
			"COUNSELING_READ",
			"COUNSELING_WRITE",
			"CONTENT_PUBLISH",
			"SELF_SERVICE",
			"LETTER_PROCESS",
			"STORE_SELL",
			"STORE_MANAGE",
			"ASSET_MANAGE",
			"PAYROLL_POST",
		],
		area: "admin",
		description:
			"Mengelola yayasan dan semua lembaga di bawahnya; satu-satunya yang melihat tampilan seluruh yayasan.",
		duties: [
			"Membuat/menghubungkan lembaga",
			"Menyetujui mutasi antar lembaga",
			"Mengatur format nomor induk yayasan",
		],
	},
	{
		code: "PRINCIPAL",
		label: "Kepala Sekolah / Pimpinan",
		module: "approvals",
		grants: [
			"APPROVE",
			"FINANCE_READ",
			"HR_READ",
			"ACADEMIC_READ",
			"ACADEMIC_WRITE",
			"LETTER_PROCESS",
			"SELF_SERVICE",
		],
		area: "admin",
		description:
			"Memutuskan persetujuan, membaca keuangan dan SDM, mengelola akademik, menandatangani surat.",
		duties: [
			"Menyetujui cuti, klaim, SK, kenaikan kelas",
			"Menandatangani surat & rapor",
			"Memantau dasbor lembaga",
		],
	},
	{
		code: "FINANCE",
		label: "Keuangan / Tagihan",
		module: "invoicing",
		grants: ["FINANCE_READ", "FINANCE_WRITE", "PAYROLL_POST", "SELF_SERVICE"],
		area: "admin",
		description:
			"Menerbitkan tagihan, mencatat pembayaran, dan melayani isi saldo dompet di loket keuangan.",
		duties: [
			"Tagihan SPP/syahriah/UKT massal",
			"Mencatat pembayaran & kuitansi",
			"Loket isi saldo dompet",
		],
		modules: ["invoicing", "wallet", "accounting", "expenses", "payroll"],
	},
	{
		code: "TREASURER",
		label: "Bendahara",
		module: "accounting",
		grants: ["FINANCE_READ", "FINANCE_WRITE", "PAYROLL_POST", "SELF_SERVICE"],
		area: "admin",
		description:
			"Jurnal, anggaran, pembayaran klaim, dan verifikasi setoran kasir toko.",
		duties: [
			"Posting jurnal & laporan keuangan",
			"Membayar klaim pegawai",
			"Menerima setoran shift kasir toko",
		],
		modules: [
			"accounting",
			"expenses",
			"invoicing",
			"wallet",
			"payroll",
			"pos",
		],
	},
	{
		code: "CASHIER",
		label: "Kasir Toko",
		module: "pos",
		grants: ["STORE_SELL", "SELF_SERVICE"],
		area: "admin",
		description:
			"Melayani penjualan di koperasi/kantin/toko kitab dan menutup shift. Tidak mengakses keuangan sekolah.",
		duties: [
			"Buka & tutup shift kasir",
			"Transaksi tunai, QRIS, kartu/sidik jari dompet",
			"Menyetor uang shift ke bendahara",
		],
		modules: ["pos"],
		limits: ["Tidak dapat membuka tagihan, jurnal, atau data siswa"],
	},
	{
		code: "STORE_MANAGER",
		label: "Pengelola Toko",
		module: "pos",
		grants: ["STORE_SELL", "STORE_MANAGE", "SELF_SERVICE"],
		area: "admin",
		description:
			"Mengelola produk, harga, stok, pembelian ke pemasok, dan laporan toko/koperasi.",
		duties: [
			"Mengatur produk & harga",
			"Pembelian/restok & stok opname",
			"Laporan laba kotor toko",
		],
		modules: ["pos"],
		target: true,
	},
	{
		code: "HR",
		label: "SDM",
		module: "employees",
		grants: ["HR_READ", "HR_WRITE", "LETTER_PROCESS", "SELF_SERVICE"],
		area: "admin",
		description:
			"Data pegawai lintas lembaga, jabatan, penugasan, rekrutmen, cuti, dan penggajian.",
		duties: [
			"Data GTK & penugasan lintas lembaga",
			"Jabatan & SK",
			"Cuti, rekrutmen, kinerja",
		],
		modules: [
			"employees",
			"recruitment",
			"time_off",
			"appraisals",
			"payroll",
			"letters",
			"sign",
			"id_cards",
		],
	},
	{
		code: "COUNSELOR",
		label: "Guru BK",
		module: "counseling",
		grants: [
			"COUNSELING_READ",
			"COUNSELING_WRITE",
			"ACADEMIC_READ",
			"SELF_SERVICE",
		],
		area: "admin",
		description:
			"Program BK, layanan klasikal, kasus & sesi konseling (data sensitif), rujukan.",
		duties: [
			"Menyusun program BK tahunan",
			"Konseling individu/kelompok & kunjungan rumah",
			"Asesmen (AUM/DCM/sosiometri) & laporan",
		],
		modules: ["counseling", "student_affairs", "students", "attendance"],
	},
	{
		code: "HUMAS",
		label: "Humas",
		module: "website",
		grants: ["CONTENT_PUBLISH", "SELF_SERVICE"],
		area: "admin",
		description: "Website, berita, dan publikasi.",
		duties: ["Mengelola halaman website", "Menerbitkan berita & pengumuman"],
		modules: ["website", "blog"],
	},
	{
		code: "STAFF",
		label: "Staf Tata Usaha",
		module: "employees",
		grants: [
			"ACADEMIC_READ",
			"ACADEMIC_WRITE",
			"LETTER_PROCESS",
			"SELF_SERVICE",
		],
		area: "admin",
		description:
			"Operator administrasi: buku induk & mutasi peserta didik, persuratan (ajuan, surat masuk/keluar, disposisi), presensi, jadwal, dan SPMB/PMB. Tidak melihat keuangan, gaji, atau konseling.",
		duties: [
			"Memproses ajuan surat dari siswa/wali/guru",
			"Mencatat surat masuk & meneruskan disposisi",
			"Mengelola buku induk, mutasi, dan nomor induk",
			"Input presensi & jadwal, layanan PPDB/SPMB",
		],
		modules: [
			"students",
			"letters",
			"sign",
			"attendance",
			"academic",
			"id_cards",
			"approvals",
		],
		limits: ["Tidak dapat melihat tagihan, gaji, atau kasus BK"],
	},
	{
		code: "OPERATOR",
		label: "Operator Data (Dapodik/EMIS/PDDIKTI)",
		module: "students",
		grants: ["ACADEMIC_READ", "ACADEMIC_WRITE", "HR_READ", "SELF_SERVICE"],
		area: "admin",
		description:
			"Menjaga kelengkapan data peserta didik, GTK, rombel, dan sinkronisasi ke Dapodik/EMIS/PDDIKTI.",
		duties: [
			"Melengkapi NIK, NISN, NUPTK",
			"Validasi rombel & penugasan mengajar",
			"Sinkron PDDIKTI (perguruan tinggi)",
		],
		modules: [
			"students",
			"employees",
			"academic",
			"attendance",
			"pddikti_connector",
		],
		target: true,
	},
	{
		code: "LIBRARIAN",
		label: "Pustakawan",
		module: "library",
		grants: ["ACADEMIC_READ", "ACADEMIC_WRITE", "SELF_SERVICE"],
		area: "admin",
		description:
			"Katalog, sirkulasi peminjaman, denda, dan e-book perpustakaan.",
		duties: [
			"Sirkulasi pinjam/kembali",
			"Katalog & eksemplar",
			"Penagihan keterlambatan",
		],
		modules: ["library"],
		target: true,
	},
	{
		code: "FACILITY",
		label: "Staf Sarana Prasarana",
		module: "assets",
		grants: ["ASSET_MANAGE", "SELF_SERVICE"],
		area: "admin",
		description:
			"Aset, peminjaman barang, tiket perbaikan, ruang, dan persediaan gudang.",
		duties: [
			"Inventaris & penyusutan aset",
			"Tiket perbaikan & peminjaman",
			"Stok gudang ATK",
		],
		modules: ["assets", "inventory"],
		target: true,
	},
	{
		code: "MUSYRIF",
		label: "Musyrif / Pembina Asrama",
		module: "boarding",
		grants: ["ACADEMIC_READ", "ACADEMIC_WRITE", "SELF_SERVICE"],
		area: "admin",
		description:
			"Pengasuhan santri: asrama & kamar, perizinan, absensi ibadah, keamanan & takzir, sambang.",
		duties: [
			"Absensi sholat berjamaah",
			"Izin keluar/pulang ber-QR",
			"Kebersihan kamar & takzir",
		],
		modules: ["boarding", "attendance", "student_affairs"],
		target: true,
	},
	{
		code: "HEALTH_OFFICER",
		label: "Petugas UKS / Poskestren",
		module: "boarding",
		grants: ["ACADEMIC_READ", "ACADEMIC_WRITE", "SELF_SERVICE"],
		area: "admin",
		description: "Catatan kunjungan kesehatan dan rujukan.",
		duties: ["Mencatat keluhan & tindakan", "Rujukan ke puskesmas"],
		modules: ["boarding"],
		target: true,
	},
	{
		code: "TEACHER",
		label: "Guru / Ustadz / Dosen / Instruktur",
		module: "academic",
		grants: ["ACADEMIC_READ", "ACADEMIC_WRITE", "SELF_SERVICE"],
		area: "guru",
		description:
			"Mengajar, presensi kelas, nilai, LMS, dan ujian di setiap lembaga tempat ia ditugaskan.",
		duties: [
			"Presensi & jurnal mengajar",
			"Penilaian sesuai kurikulum lembaga",
			"Wali kelas / dosen PA bila ditugaskan",
		],
	},
	{
		code: "STUDENT",
		label: "Peserta didik (portal)",
		module: "students",
		grants: ["PORTAL_SELF", "SELF_SERVICE"],
		area: "siswa",
		description:
			"Data milik sendiri: jadwal, tugas, ujian, nilai, dompet, ajuan surat, konseling.",
	},
	{
		code: "GUARDIAN",
		label: "Wali (portal)",
		module: "students",
		grants: ["PORTAL_SELF", "SELF_SERVICE"],
		area: "wali",
		description:
			"Data anak di semua lembaga: tagihan, kehadiran, nilai, izin, sambang, surat.",
	},
	{
		code: "PPDB_APPLICANT",
		label: "Calon peserta didik",
		module: "students",
		grants: [],
		area: "publik",
		description: "Hanya formulir pendaftaran sampai diterima.",
	},
];

export const PERMISSION_LABELS: Record<Permission, string> = {
	MANAGE: "Kelola sistem",
	APPROVE: "Memutuskan persetujuan",
	FINANCE_READ: "Baca keuangan",
	FINANCE_WRITE: "Tulis keuangan",
	HR_READ: "Baca SDM",
	HR_WRITE: "Tulis SDM",
	ACADEMIC_READ: "Baca akademik",
	ACADEMIC_WRITE: "Tulis akademik",
	COUNSELING_READ: "Baca konseling",
	COUNSELING_WRITE: "Tulis konseling",
	CONTENT_PUBLISH: "Terbitkan konten",
	PORTAL_SELF: "Data milik sendiri",
	SELF_SERVICE: "Swalayan",
	LETTER_PROCESS: "Persuratan",
	STORE_SELL: "Kasir toko",
	STORE_MANAGE: "Kelola toko",
	ASSET_MANAGE: "Kelola sarpras",
	PAYROLL_POST: "Posting periode gaji",
};

/** Izin yang dulu usulan; kini semuanya ada di backend. Dipertahankan kosong agar impor lama aman. */
export const TARGET_PERMISSIONS = new Set<Permission>([]);

export const ALL_PERMISSIONS = Object.keys(PERMISSION_LABELS) as Permission[];

function baseRole(code: string): RoleDef {
	const known = ROLES.find((r) => r.code === code);
	if (known) return known;
	// Peran kustom tidak ada di katalog bawaan: jangan tampilkan peran admin sebagai
	// gantinya. Izin efektifnya tetap datang dari `/auth/me` (`permissions`).
	return {
		code,
		label: `Peran kustom (${code})`,
		module: null,
		grants: [],
		area: "admin",
		description:
			"Peran kustom ruang kerja ini; izinnya diatur di halaman Peran & izin.",
	};
}

/** Peran bawaan + izinnya (cerminan `ROLE_GRANTS` backend). */
export function roleByCode(code: string): RoleDef {
	return baseRole(code);
}

export function grants(code: string, permission: Permission): boolean {
	return roleByCode(code).grants.includes(permission);
}

/**
 * Apakah pengguna boleh mengelola ruang kerja (menu admin: pengguna, peran,
 * pengaturan)? Satu sumber untuk sidebar (`liveNav`), halaman `/roles`, dan
 * komponen lain — K-53 P2-3: dulu tiap tempat menghitung sendiri sehingga
 * label "Peran & izin" dan "Peran saya" bisa berbeda untuk orang yang sama.
 */
export function canManageWorkspace(input: {
	isSuperadmin?: boolean;
	roleCode?: string | null;
	permissions?: readonly string[] | null;
}): boolean {
	if (input.isSuperadmin) return true;
	const serverGrants = input.permissions && input.permissions.length > 0;
	if (serverGrants) return input.permissions!.includes("MANAGE");
	return Boolean(input.roleCode?.includes("ADMIN"));
}

/** Label halaman/link peran yang sama di sidebar dan judul halaman `/roles`. */
export function rolesLabel(canManage: boolean): string {
	return canManage ? "Peran & izin" : "Peran saya";
}

/**
 * Kunci fitur stabil untuk matriks akses dan kebijakan persetujuan.
 *
 * Bentuknya `<modul>/<tabel>` — sama dengan `feature_key` yang dipakai jalur generik
 * backend (`generic_crud::feature_key`), sehingga aturan yang disimpan di sini benar
 * benar ditegakkan saat data ditulis lewat `/api/v1/rows/{modul}/{tabel}`.
 */
export function featureKey(view: {
	module?: string;
	key: string;
	table?: string;
}): string {
	return `${view.module ?? "core"}/${view.table ?? view.key}`;
}

/** Satu baris override akses fitur dari `/auth/me` atau `/roles/{code}/features`. */
export interface FeatureGrant {
	feature_key: string;
	can_view: boolean;
	can_create: boolean;
	can_edit: boolean;
	can_delete: boolean;
}

/**
 * Keputusan override untuk satu layar: `true`/`false` bila peran diatur untuk fitur
 * itu, `undefined` bila belum ada aturan (pakai izin peran seperti biasa).
 */
export function featureAllows(
	grants: readonly FeatureGrant[] | null | undefined,
	module: string | undefined,
	table: string | undefined,
	action: FeatureAction,
): boolean | undefined {
	if (!grants?.length) return undefined;
	const key = `${module ?? "core"}/${table ?? ""}`;
	const grant = grants.find((item) => item.feature_key === key);
	if (!grant) return undefined;
	switch (action) {
		case "view":
			return grant.can_view;
		case "create":
			return grant.can_create;
		case "edit":
			return grant.can_edit;
		case "delete":
			return grant.can_delete;
	}
}

export interface FeatureView {
	module?: string;
	key: string;
	table?: string;
	read?: Permission | Permission[];
	write?: Permission;
	readonly?: boolean;
	create?: boolean;
}
