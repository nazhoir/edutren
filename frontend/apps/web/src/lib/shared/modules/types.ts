import type { InstitutionCategory } from "@edutren/i18n-terms";
import type { FieldOverride, Permission, Row } from "../core/types";

/** Skala ruang kerja tempat sebuah layar berlaku (K-60). */
export type ViewScope = "FOUNDATION" | "INSTITUTION";

export interface FormSection {
	title: string;
	description?: string;
	fields: string[];
	/**
	 * Larik baris anak yang diisi bersamaan dengan formulir induk (mis. riwayat
	 * pendidikan pegawai). Hanya dirender saat menambah; ubah tidak menyentuh larik.
	 */
	repeater?: RepeaterConfig;
}

export interface RepeaterConfig {
	/** Kunci payload larik (mis. `educations`). */
	field: string;
	/** Tabel anak yang menjadi sumber definisi kolom. */
	table: string;
	/** Kolom anak yang ditampilkan sebagai input. */
	fields: string[];
	/** Jumlah baris minimum yang harus diisi. */
	min?: number;
	/** Label tombol tambah baris. */
	addLabel?: string;
	/** Keterangan di bawah judul bagian. */
	hint?: string;
}

export interface ChildConfig {
	table: string;
	fk: string;
	label: string;
	columns?: string[];
	/** Izinkan tambah baris anak dari tab detail. */
	create?: boolean;
}

export interface ViewConfig {
	/** Segmen URL: /modules/<modul>/<key>. */
	key: string;
	/** Kode modul pemilik, diisi registri untuk matriks akses fitur. */
	module?: string;
	/**
	 * Modul induk pemilik data untuk layar modul faset (fitur induk yang dijadikan
	 * modul sendiri, `facets.ts`). Endpoint, jalur generik, dan akses fitur memakai
	 * modul ini; menu dan pemasangan memakai kode faset.
	 */
	dataModule?: string;
	table: string;
	label: string;
	singular: string;
	description?: string;
	icon?: string;
	/** Kelompok menu di dalam modul. */
	group?: string;
	columns?: string[];
	/** Kolom daftar per jenis lembaga (mis. mahasiswa menampilkan prodi & angkatan). */
	columnsBy?: Partial<Record<InstitutionCategory, string[]>>;
	search?: string[];
	filters?: string[];
	sort?: { field: string; dir: "asc" | "desc" };
	form?: FormSection[];
	fields?: Record<string, FieldOverride>;
	/** Tanpa tambah/ubah (log, ledger, hasil hitung). */
	readonly?: boolean;
	create?: boolean;
	/** Ubah diizinkan? Kembalikan alasan bila tidak. */
	editBlocked?: (row: Row) => string | null;
	/** Hapus hanya untuk draf; kembalikan alasan bila tidak boleh. */
	deleteBlocked?: (row: Row) => string | null;
	/** Arsip menggantikan hapus untuk data induk. */
	archivable?: boolean;
	/** Izin baca (salah satu cukup bila berupa larik). */
	read?: Permission | Permission[];
	write?: Permission;
	importable?: boolean;
	exportable?: boolean;
	children?: ChildConfig[] | false;
	/** Komponen kustom pengganti daftar generik. */
	custom?: string;
	/** Komponen kustom tambahan di halaman detail. */
	detailPanel?: string;
	/** Halaman detail khusus, pola dengan `{id}` (mis. `/employees/{id}`). */
	detailPath?: string;
	/** Tidak tampil di menu (hanya sebagai tab anak / tujuan tautan). */
	hidden?: boolean;
	/** Saring baris bawaan (mis. hanya siswa). */
	scope?: (row: Row) => boolean;
	/** Data sensitif: tampilkan peringatan akses. */
	sensitive?: string;
	/** Label tombol tambah. */
	createLabel?: string;
	/** Halaman tambah khusus; bila ada, tombol tambah membuka rute ini. */
	createPath?: string;
	/** Jenis lembaga tempat layar ini berlaku (kosong = semua). */
	units?: InstitutionCategory[];
	/**
	 * Skala ruang kerja tempat layar ini tampil (kosong = kedua skala). Layar
	 * operasional akademik hanya untuk lembaga; data dasar akademik tampil juga
	 * di yayasan dan diturunkan ke lembaga (K-60).
	 */
	scopes?: ViewScope[];
	/**
	 * K-61: data dasar yang ditetapkan Yayasan. Lembaga yang terhubung Yayasan
	 * hanya membaca; lembaga mandiri dan yayasan tetap menulis.
	 */
	foundationManaged?: boolean;
	/** Label per jenis lembaga (mis. "Rombel" vs "Kelas diniyah"). */
	labels?: Partial<Record<InstitutionCategory, string>>;
}

export interface ModuleUi {
	code: string;
	label: string;
	icon: string;
	description: string;
	views: ViewConfig[];
	/** Komponen beranda modul kustom (opsional). */
	home?: string;
	/** Jenis lembaga tempat modul ini berlaku (kosong = semua). */
	units?: InstitutionCategory[];
}
