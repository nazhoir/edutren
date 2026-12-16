// Yayasan dan lembaga contoh. Satu sumber untuk seed, switch lembaga, dan label istilah.
import type { InstitutionCategory } from "@edutren/i18n-terms";

export type UnitCalendar = "MASEHI" | "HIJRI";

/** Jenis pendidikan diniyah: formal (PDF), takmiliyah (MDT), dan mu'adalah (SPM). */
export type DiniyahType = "PDF" | "MDT" | "SPM";

export const DINIYAH_TYPE_LABEL: Record<DiniyahType, string> = {
	PDF: "Pendidikan Diniyah Formal (PDF)",
	MDT: "Madrasah Diniyah Takmiliyah (MDT)",
	SPM: "Satuan Pendidikan Mu'adalah (SPM)",
};

/** Identitas statistik lembaga; hanya yang berlaku untuk jenis lembaga diisi. */
export const UNIT_IDENTIFIERS = { npsn: "NPSN", nsm: "NSM", nspp: "NSPP", nsmd: "NSMD" } as const;
export type UnitIdentifierKey = keyof typeof UNIT_IDENTIFIERS;

export interface UnitInfo {
	id: string;
	name: string;
	short: string;
	/** Kode lembaga dipakai di nomor induk dan nomor surat. */
	code: string;
	category: InstitutionCategory;
	level: string;
	npsn?: string;
	nsm?: string;
	nspp?: string;
	nsmd?: string;
	/** Kalender tampilan bulan/tahun: pondok & diniyah memakai Hijriah. */
	calendar: UnitCalendar;
	governance: "MANAGED" | "AFFILIATED";
	address: string;
	head: string;
	/** Jenis diniyah; hanya untuk kategori DINIYAH. */
	diniyahType?: DiniyahType;
	/** Lembaga induk (PDF & SPM wajib berada di pondok pesantren). */
	parentId?: string;
}

export const FOUNDATION = {
	id: "fdn-alhikmah",
	name: "Yayasan Pendidikan Al-Hikmah",
	short: "Yayasan",
	code: "YPAH",
	deed: "AHU-0012345.AH.01.04.Tahun 2015",
	address: "Jl. Pesantren No. 1, Cibiru, Bandung",
} as const;

/** Nilai `unitId` untuk tampilan seluruh yayasan (hanya Admin Yayasan). */
export const ALL_UNITS = "all";

export const UNITS: UnitInfo[] = [
	{ id: "unit-sma", name: "SMA Al-Hikmah", short: "SMA", code: "SMAAH", category: "FORMAL", level: "SMA", npsn: "20212345", calendar: "MASEHI", governance: "MANAGED", address: "Jl. Pesantren No. 12, Bandung", head: "Kepala Sekolah" },
	{ id: "unit-smp", name: "SMP Al-Hikmah", short: "SMP", code: "SMPAH", category: "FORMAL", level: "SMP", npsn: "20212346", calendar: "MASEHI", governance: "MANAGED", address: "Jl. Pesantren No. 14, Bandung", head: "Kepala Sekolah" },
	{ id: "unit-ponpes", name: "Pondok Pesantren Al-Hikmah", short: "Pondok", code: "PPAH", category: "PESANTREN", level: "Pondok", nspp: "510032730011", calendar: "HIJRI", governance: "MANAGED", address: "Jl. Pesantren No. 1, Bandung", head: "Mudir" },
	{ id: "unit-pdf", name: "Pendidikan Diniyah Formal Al-Hikmah", short: "PDF", code: "PDFAH", category: "DINIYAH", level: "Diniyah Formal", nsm: "510032730013", calendar: "HIJRI", governance: "MANAGED", address: "Kompleks Pondok Pesantren, Jl. Pesantren No. 1, Bandung", head: "Kepala Madrasah", diniyahType: "PDF", parentId: "unit-ponpes" },
	{ id: "unit-spm", name: "Satuan Pendidikan Mu'adalah Al-Hikmah", short: "SPM", code: "SPMAH", category: "DINIYAH", level: "Mu'adalah", nsm: "510032730014", calendar: "HIJRI", governance: "MANAGED", address: "Kompleks Pondok Pesantren, Jl. Pesantren No. 2, Bandung", head: "Mudir", diniyahType: "SPM", parentId: "unit-ponpes" },
	{ id: "unit-madin", name: "Madrasah Diniyah Takmiliyah Al-Hikmah", short: "MDT", code: "MDTAH", category: "DINIYAH", level: "Diniyah Takmiliyah", nsmd: "510032730012", calendar: "HIJRI", governance: "MANAGED", address: "Jl. Pesantren No. 3, Bandung", head: "Kepala Madrasah", diniyahType: "MDT" },
	{ id: "unit-stai", name: "STAI Al-Hikmah", short: "STAI", code: "STAIAH", category: "HIGHER_ED", level: "Perguruan tinggi", npsn: "213045", calendar: "MASEHI", governance: "AFFILIATED", address: "Jl. Cibiru Raya No. 8, Bandung", head: "Ketua" },
	{ id: "unit-lkp", name: "LKP Al-Hikmah Komputer", short: "LKP", code: "LKPAH", category: "NON_FORMAL", level: "Kursus", npsn: "K9988776", calendar: "MASEHI", governance: "MANAGED", address: "Jl. Cibiru Raya No. 10, Bandung", head: "Direktur" },
];

/** "NPSN 20212345 · NSM 12345678" — hanya identitas yang terisi. */
export function unitIdentifiers(unit: Record<string, unknown> | UnitInfo | null | undefined): string {
	if (!unit) return "—";
	const row = unit as Record<string, unknown>;
	return (
		(Object.keys(UNIT_IDENTIFIERS) as UnitIdentifierKey[])
			.filter((key) => row[key])
			.map((key) => `${UNIT_IDENTIFIERS[key]} ${String(row[key])}`)
			.join(" · ") || "—"
	);
}

const BY_ID = new Map(UNITS.map((u) => [u.id, u]));

export function unitInfo(id: string | null | undefined): UnitInfo | undefined {
	return id ? BY_ID.get(id) : undefined;
}

export function unitName(id: unknown): string {
	if (id === ALL_UNITS) return `${FOUNDATION.name} (semua lembaga)`;
	if (id === FOUNDATION.id) return FOUNDATION.name;
	return BY_ID.get(String(id))?.name ?? String(id ?? "—");
}

export function unitCategory(id: string | null | undefined): InstitutionCategory {
	return BY_ID.get(String(id))?.category ?? "FORMAL";
}

/** Label jenis diniyah dari baris `core_units.diniyah_type` atau `UnitInfo`. */
export function diniyahTypeLabel(value: unknown): string | null {
	const type = (typeof value === "object" && value !== null ? (value as UnitInfo).diniyahType : value) as DiniyahType;
	return DINIYAH_TYPE_LABEL[type] ?? null;
}

/** Diniyah formal (PDF/SPM) wajib berada di bawah pondok pesantren. */
export function requiresPesantren(type: unknown): boolean {
	return type === "PDF" || type === "SPM";
}

/** Label nomor induk lembaga per jenis lembaga (siswa/peserta didik). */
export const MEMBER_NUMBER_LABEL: Record<InstitutionCategory, string> = {
	FORMAL: "NIS",
	PESANTREN: "Nomor induk santri",
	DINIYAH: "Nomor induk santri",
	HIGHER_ED: "NIM",
	NON_FORMAL: "Nomor peserta",
};

export const PERIOD_LABEL: Record<InstitutionCategory, string> = {
	FORMAL: "2026/2027 Ganjil",
	PESANTREN: "1448 H · 2026/2027 Ganjil",
	DINIYAH: "1448 H · 2026/2027 Ganjil",
	HIGHER_ED: "Semester Ganjil 2026/2027",
	NON_FORMAL: "Gelombang IV 2026",
};
