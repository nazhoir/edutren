// Istilah tampilan untuk kode teknis yang bocor ke layar (`FOUNDATION`, `READ`, `students.directory`).
// Pengguna membaca bahasa Indonesia, bukan konstanta kode.

const SCOPE: Record<string, string> = {
	FOUNDATION: "Yayasan",
	INSTITUTION: "Lembaga",
	GROUP: "Kelompok modul",
	MODULE: "Modul",
	WORKSPACE: "Ruang kerja",
};

const SHARING_MODE: Record<string, string> = {
	READ: "Baca data",
	AGGREGATE: "Ringkasan saja",
};

const CLASSIFICATION: Record<string, string> = {
	public: "Publik",
	internal: "Internal",
	personal: "Data pribadi",
	sensitive: "Sensitif",
};

const DATASET: Record<string, string> = {
	"students.directory": "Direktori peserta didik",
	"employees.directory": "Direktori pegawai",
	"invoicing.receivable_summary": "Ringkasan piutang tagihan",
	"academic.enrollment_stats": "Statistik pendaftaran akademik",
};

const COLUMN: Record<string, string> = {
	full_name: "Nama lengkap",
	nisn: "NISN",
	nis: "NIS",
	nip: "NIP",
	email: "Surel",
	phone: "Telepon",
};

const lookup = (
	table: Record<string, string>,
	value: string | null | undefined,
	fallback?: string,
): string => {
	if (!value) return "—";
	return (
		table[value] ??
		fallback ??
		value
			.replace(/[._]/g, " ")
			.toLowerCase()
			.replace(/^./, (c) => c.toUpperCase())
	);
};

export const scopeLabel = (value: string | null | undefined): string =>
	lookup(SCOPE, value);
export const sharingModeLabel = (value: string | null | undefined): string =>
	lookup(SHARING_MODE, value);
export const classificationLabel = (value: string | null | undefined): string =>
	lookup(CLASSIFICATION, value?.toLowerCase());
export const datasetLabel = (value: string | null | undefined): string =>
	lookup(DATASET, value);
export const columnTerm = (value: string | null | undefined): string =>
	lookup(COLUMN, value);
