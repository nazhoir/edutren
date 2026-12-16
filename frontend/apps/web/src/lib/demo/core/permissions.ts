// Cerminan ROLE_GRANTS (backend/crates/postren-core/src/permissions.rs) dan ROLE_SPECS
// (backend/crates/postren-shared/src/roles.rs). Peran *_ADMIN memakai hak ADMIN.
// Peran bertanda `target` dan izin LETTER_PROCESS/STORE_*/ASSET_MANAGE belum ada di backend —
// diusulkan agar tugas staf jelas dan toko terpisah dari keuangan (task 1796977994).
import { ALL_UNITS } from "../data/units";
import { customRole, customRoles, roleAccess, type CustomRole, type FeatureAction } from "./customRoles.svelte";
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
];
const FINANCE: Permission[] = ["FINANCE_READ", "FINANCE_WRITE", "SELF_SERVICE"];
const HR: Permission[] = ["HR_READ", "HR_WRITE", "LETTER_PROCESS", "SELF_SERVICE"];
const PRINCIPAL: Permission[] = ["APPROVE", "FINANCE_READ", "HR_READ", "ACADEMIC_READ", "ACADEMIC_WRITE", "LETTER_PROCESS", "SELF_SERVICE"];
const COUNSELOR: Permission[] = ["COUNSELING_READ", "COUNSELING_WRITE", "ACADEMIC_READ", "SELF_SERVICE"];
const TEACHER: Permission[] = ["ACADEMIC_READ", "ACADEMIC_WRITE", "SELF_SERVICE"];
const HUMAS: Permission[] = ["CONTENT_PUBLISH", "SELF_SERVICE"];
const PORTAL: Permission[] = ["PORTAL_SELF", "SELF_SERVICE"];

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
	{ code: "INSTITUTION_ADMIN", label: "Admin Lembaga", module: null, grants: ADMIN, area: "admin", description: "Mengelola seluruh modul, pengguna, dan pengaturan lembaga tempat ia ditugaskan.", duties: ["Mengundang pengguna dan memberi peran", "Mengaktifkan modul & pengaturan lembaga", "Menetapkan tahun ajaran dan semester aktif"] },
	{ code: "FOUNDATION_ADMIN", label: "Admin Yayasan", module: null, grants: ADMIN, area: "admin", description: "Mengelola yayasan dan semua lembaga di bawahnya; satu-satunya yang melihat tampilan seluruh yayasan.", duties: ["Membuat/menghubungkan lembaga", "Menyetujui mutasi antar lembaga", "Mengatur format nomor induk yayasan"] },
	{ code: "PRINCIPAL", label: "Kepala Sekolah / Pimpinan", module: "approvals", grants: PRINCIPAL, area: "admin", description: "Memutuskan persetujuan, membaca keuangan dan SDM, mengelola akademik, menandatangani surat.", duties: ["Menyetujui cuti, klaim, SK, kenaikan kelas", "Menandatangani surat & rapor", "Memantau dasbor lembaga"] },
	{ code: "FINANCE", label: "Keuangan / Tagihan", module: "invoicing", grants: FINANCE, area: "admin", description: "Menerbitkan tagihan, mencatat pembayaran, dan melayani isi saldo dompet di loket keuangan.", duties: ["Tagihan SPP/syahriah/UKT massal", "Mencatat pembayaran & kuitansi", "Loket isi saldo dompet"], modules: ["invoicing", "wallet", "accounting", "expenses", "payroll"] },
	{ code: "TREASURER", label: "Bendahara", module: "accounting", grants: FINANCE, area: "admin", description: "Jurnal, anggaran, pembayaran klaim, dan verifikasi setoran kasir toko.", duties: ["Posting jurnal & laporan keuangan", "Membayar klaim pegawai", "Menerima setoran shift kasir toko"], modules: ["accounting", "expenses", "invoicing", "wallet", "payroll", "pos"] },
	{ code: "CASHIER", label: "Kasir Toko", module: "pos", grants: ["STORE_SELL", "SELF_SERVICE"], area: "admin", description: "Melayani penjualan di koperasi/kantin/toko kitab dan menutup shift. Tidak mengakses keuangan sekolah.", duties: ["Buka & tutup shift kasir", "Transaksi tunai, QRIS, kartu/sidik jari dompet", "Menyetor uang shift ke bendahara"], modules: ["pos"], limits: ["Tidak dapat membuka tagihan, jurnal, atau data siswa"] },
	{ code: "STORE_MANAGER", label: "Pengelola Toko", module: "pos", grants: ["STORE_SELL", "STORE_MANAGE", "SELF_SERVICE"], area: "admin", description: "Mengelola produk, harga, stok, pembelian ke pemasok, dan laporan toko/koperasi.", duties: ["Mengatur produk & harga", "Pembelian/restok & stok opname", "Laporan laba kotor toko"], modules: ["pos"], target: true },
	{ code: "HR", label: "SDM", module: "employees", grants: HR, area: "admin", description: "Data pegawai lintas lembaga, jabatan, penugasan, rekrutmen, cuti, dan penggajian.", duties: ["Data GTK & penugasan lintas lembaga", "Jabatan & SK", "Cuti, rekrutmen, kinerja"], modules: ["employees", "recruitment", "time_off", "appraisals", "payroll", "letters", "sign", "id_cards"] },
	{ code: "COUNSELOR", label: "Guru BK", module: "counseling", grants: COUNSELOR, area: "admin", description: "Program BK, layanan klasikal, kasus & sesi konseling (data sensitif), rujukan.", duties: ["Menyusun program BK tahunan", "Konseling individu/kelompok & kunjungan rumah", "Asesmen (AUM/DCM/sosiometri) & laporan"], modules: ["counseling", "student_affairs", "students", "attendance"] },
	{ code: "HUMAS", label: "Humas", module: "website", grants: HUMAS, area: "admin", description: "Website, berita, dan publikasi.", duties: ["Mengelola halaman website", "Menerbitkan berita & pengumuman"], modules: ["website", "blog"] },
	{ code: "STAFF", label: "Staf Tata Usaha", module: "employees", grants: ["ACADEMIC_READ", "ACADEMIC_WRITE", "LETTER_PROCESS", "SELF_SERVICE"], area: "admin", description: "Operator administrasi: buku induk & mutasi peserta didik, persuratan (ajuan, surat masuk/keluar, disposisi), presensi, jadwal, dan SPMB/PMB. Tidak melihat keuangan, gaji, atau konseling.", duties: ["Memproses ajuan surat dari siswa/wali/guru", "Mencatat surat masuk & meneruskan disposisi", "Mengelola buku induk, mutasi, dan nomor induk", "Input presensi & jadwal, layanan PPDB/SPMB"], modules: ["students", "letters", "sign", "attendance", "academic", "id_cards", "approvals"], limits: ["Tidak dapat melihat tagihan, gaji, atau kasus BK"] },
	{ code: "OPERATOR", label: "Operator Data (Dapodik/EMIS/PDDIKTI)", module: "students", grants: ["ACADEMIC_READ", "ACADEMIC_WRITE", "HR_READ", "SELF_SERVICE"], area: "admin", description: "Menjaga kelengkapan data peserta didik, GTK, rombel, dan sinkronisasi ke Dapodik/EMIS/PDDIKTI.", duties: ["Melengkapi NIK, NISN, NUPTK", "Validasi rombel & penugasan mengajar", "Sinkron PDDIKTI (perguruan tinggi)"], modules: ["students", "employees", "academic", "attendance", "pddikti_connector"], target: true },
	{ code: "LIBRARIAN", label: "Pustakawan", module: "library", grants: ["ACADEMIC_READ", "ACADEMIC_WRITE", "SELF_SERVICE"], area: "admin", description: "Katalog, sirkulasi peminjaman, denda, dan e-book perpustakaan.", duties: ["Sirkulasi pinjam/kembali", "Katalog & eksemplar", "Penagihan keterlambatan"], modules: ["library"], target: true },
	{ code: "FACILITY", label: "Staf Sarana Prasarana", module: "assets", grants: ["ASSET_MANAGE", "SELF_SERVICE"], area: "admin", description: "Aset, peminjaman barang, tiket perbaikan, ruang, dan persediaan gudang.", duties: ["Inventaris & penyusutan aset", "Tiket perbaikan & peminjaman", "Stok gudang ATK"], modules: ["assets", "inventory"], target: true },
	{ code: "MUSYRIF", label: "Musyrif / Pembina Asrama", module: "boarding", grants: ["ACADEMIC_READ", "ACADEMIC_WRITE", "SELF_SERVICE"], area: "admin", description: "Pengasuhan santri: asrama & kamar, perizinan, absensi ibadah, keamanan & takzir, sambang.", duties: ["Absensi sholat berjamaah", "Izin keluar/pulang ber-QR", "Kebersihan kamar & takzir"], modules: ["boarding", "attendance", "student_affairs"], target: true },
	{ code: "HEALTH_OFFICER", label: "Petugas UKS / Poskestren", module: "boarding", grants: ["ACADEMIC_READ", "ACADEMIC_WRITE", "SELF_SERVICE"], area: "admin", description: "Catatan kunjungan kesehatan dan rujukan.", duties: ["Mencatat keluhan & tindakan", "Rujukan ke puskesmas"], modules: ["boarding"], target: true },
	{ code: "TEACHER", label: "Guru / Ustadz / Dosen / Instruktur", module: "academic", grants: TEACHER, area: "guru", description: "Mengajar, presensi kelas, nilai, LMS, dan ujian di setiap lembaga tempat ia ditugaskan.", duties: ["Presensi & jurnal mengajar", "Penilaian sesuai kurikulum lembaga", "Wali kelas / dosen PA bila ditugaskan"] },
	{ code: "STUDENT", label: "Peserta didik (portal)", module: "students", grants: PORTAL, area: "siswa", description: "Data milik sendiri: jadwal, tugas, ujian, nilai, dompet, ajuan surat, konseling." },
	{ code: "GUARDIAN", label: "Wali (portal)", module: "students", grants: PORTAL, area: "wali", description: "Data anak di semua lembaga: tagihan, kehadiran, nilai, izin, sambang, surat." },
	{ code: "PPDB_APPLICANT", label: "Calon peserta didik", module: "students", grants: [], area: "publik", description: "Hanya formulir pendaftaran sampai diterima." },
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
	LETTER_PROCESS: "Persuratan (target)",
	STORE_SELL: "Kasir toko (target)",
	STORE_MANAGE: "Kelola toko (target)",
	ASSET_MANAGE: "Kelola sarpras (target)",
};

export const TARGET_PERMISSIONS = new Set<Permission>(["LETTER_PROCESS", "STORE_SELL", "STORE_MANAGE", "ASSET_MANAGE"]);

export const ALL_PERMISSIONS = Object.keys(PERMISSION_LABELS) as Permission[];

function baseRole(code: string): RoleDef {
	return ROLES.find((r) => r.code === code) ?? fromCustom(customRole(code)) ?? (ROLES[0] as RoleDef);
}

/** Peran dengan izin efektif (override pengelola bila ada). */
export function roleByCode(code: string): RoleDef {
	const base = baseRole(code);
	return { ...base, grants: roleAccess(code)?.grants ?? base.grants };
}

/** Peran kustom berperilaku seperti peran inti: seluruh izin dipilih pengelola. */
function fromCustom(role: CustomRole | undefined): RoleDef | undefined {
	return role ? { code: role.code, label: role.label, module: null, grants: role.grants, area: "admin", description: role.description || "Peran kustom.", target: true } : undefined;
}

export function grants(code: string, permission: Permission): boolean {
	return roleByCode(code).grants.includes(permission);
}

/** Semua peran: inti, per modul, dan kustom — dengan izin efektif. */
export function allRoles(): RoleDef[] {
	return [...ROLES, ...customRoles().map((r) => fromCustom(r) as RoleDef)].map((r) => ({ ...r, grants: roleAccess(r.code)?.grants ?? r.grants }));
}

/** Kunci fitur stabil untuk matriks akses dan kebijakan persetujuan. */
export function featureKey(view: { module?: string; key: string; table?: string }): string {
	return `${view.module ?? view.table ?? "core"}/${view.key}`;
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

/** Akses bawaan diturunkan dari izin baca/tulis dan sifat tampilan. */
export function defaultFeatureActions(code: string, view: FeatureView): FeatureAction[] {
	const can = (permission: Permission | Permission[]): boolean => (Array.isArray(permission) ? permission.some((p) => grants(code, p)) : grants(code, permission));
	const out: FeatureAction[] = [];
	if (!view.read || can(view.read)) out.push("view");
	const writable = !view.write || grants(code, view.write);
	if (!view.readonly && view.create !== false && writable) out.push("create");
	if (!view.readonly && writable) out.push("edit", "delete");
	return out;
}

/** Aksi efektif sebuah fitur untuk peran: override pengelola, atau turunan izin. */
export function featureActions(code: string, view: FeatureView): FeatureAction[] {
	const explicit = roleAccess(code)?.features?.[featureKey(view)];
	return explicit ? [...explicit] : defaultFeatureActions(code, view);
}

export function hasFeature(code: string, view: FeatureView, action: FeatureAction): boolean {
	return featureActions(code, view).includes(action);
}

/** Peran yang boleh dipilih: peran inti + peran milik modul aktif (BR roles.rs), plus peran kustom lembaga itu. */
export function availableRoles(active: ReadonlySet<string>, unit?: string): RoleDef[] {
	return allRoles().filter((r) => {
		if (r.module !== null && !active.has(r.module)) return false;
		if (unit === undefined) return true;
		const own = customRole(r.code);
		return !own || own.unit_id === ALL_UNITS || own.unit_id === unit;
	});
}
