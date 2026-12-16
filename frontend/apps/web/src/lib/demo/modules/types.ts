import type { InstitutionCategory } from "@postren/i18n-terms";
import type { FieldOverride, Permission, Row } from "../core/types";

export interface FormSection {
	title: string;
	description?: string;
	fields: string[];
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
	/** Segmen URL: /demo/admin/modules/<modul>/<key>. */
	key: string;
	/** Kode modul pemilik, diisi registri untuk matriks akses fitur. */
	module?: string;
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
	/** Tidak tampil di menu (hanya sebagai tab anak / tujuan tautan). */
	hidden?: boolean;
	/** Saring baris bawaan (mis. hanya siswa). */
	scope?: (row: Row) => boolean;
	/** Data sensitif: tampilkan peringatan akses. */
	sensitive?: string;
	/** Label tombol tambah. */
	createLabel?: string;
	/** Jenis lembaga tempat layar ini berlaku (kosong = semua). */
	units?: InstitutionCategory[];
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
