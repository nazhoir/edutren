// Document numbering: subjects, tokens, and a client-side replica of the token render (K-51).
// The replica must keep producing the same result as the backend `render_pattern` for tokens
// that need no server context (classification/study program/program use the same
// default values).
export interface NumberFormat {
	id: string;
	subject: string;
	kind: string | null;
	pattern: string;
	reset_period: string;
	padding: number;
	next_value: number;
	description: string | null;
}

export const NUMBER_SUBJECTS: { code: string; label: string; hint: string }[] =
	[
		{
			code: "FOUNDATION_PERSON",
			label: "Nomor Induk Yayasan (NIY)",
			hint: "Satu orang lintas lembaga",
		},
		{
			code: "STUDENT",
			label: "Nomor induk peserta didik (NIS/NIM)",
			hint: "Per lembaga",
		},
		{
			code: "EMPLOYEE",
			label: "Nomor induk pegawai (NIP)",
			hint: "Per lembaga",
		},
		{
			code: "LETTER",
			label: "Nomor surat keluar & SK",
			hint: "Tambahkan jenis surat bila tiap jenis punya pola",
		},
		{ code: "CERTIFICATE", label: "Nomor sertifikat / piagam", hint: "" },
		{ code: "TRANSFER", label: "Nomor mutasi / pindah lembaga", hint: "" },
		{
			code: "INVOICE",
			label: "Nomor faktur / tagihan",
			hint: "Bawaan: INV/{TAHUN}/{BULAN}/{SEQ:5}",
		},
		{
			code: "JOURNAL",
			label: "Nomor jurnal akuntansi",
			hint: "Bawaan: JRN/{TAHUN}/{BULAN}/{SEQ:5}",
		},
		{
			code: "POS_SALE",
			label: "Nomor penjualan kasir (POS)",
			hint: "Bawaan: POS/{TAHUN}/{BULAN}/{SEQ:5}",
		},
	];

export const NUMBER_TOKENS: [string, string][] = [
	[
		"{SEQ:4}",
		"nomor urut 4 digit (ganti angka sesuai panjang; {SEQ5} juga dikenali)",
	],
	["{TAHUN}", "tahun Masehi berjalan"],
	["{TAHUN_MASUK}", "tahun masuk / TMT"],
	["{YY}", "2 digit tahun"],
	["{BULAN}", "bulan 2 digit (01–12)"],
	["{TAHUN_HIJRIAH}", "tahun Hijriah berjalan (perkiraan)"],
	["{BULAN_ROMAWI}", "bulan dalam angka Romawi"],
	["{KLASIFIKASI}", "kode klasifikasi arsip surat (bawaan PP.03)"],
	["{KODE_PRODI}", "kode program studi (bawaan 101)"],
	["{PROGRAM}", "kode program (bawaan UMUM)"],
	["{KODE_LEMBAGA}", "kode lembaga pengguna format (bawaan LEMBAGA)"],
];

const ROMAN = [
	"I",
	"II",
	"III",
	"IV",
	"V",
	"VI",
	"VII",
	"VIII",
	"IX",
	"X",
	"XI",
	"XII",
];

/** Replika `render_pattern_at` backend (lihat backend/crates/edutren-shared/src/numbering.rs). */
export function renderNumberPattern(
	pattern: string,
	seq: number,
	padding: number,
	now = new Date(),
): string {
	const year = now.getUTCFullYear();
	const month = now.getUTCMonth() + 1;
	const out = pattern
		.replaceAll("{TAHUN_MASUK}", String(year))
		.replaceAll("{TAHUN_HIJRIAH}", String(year - 578))
		.replaceAll("{TAHUN}", String(year))
		.replaceAll("{YY}", String(year % 100).padStart(2, "0"))
		.replaceAll("{BULAN}", String(month).padStart(2, "0"))
		.replaceAll("{BULAN_ROMAWI}", ROMAN[month - 1] ?? "I")
		.replaceAll("{KLASIFIKASI}", "PP.03")
		.replaceAll("{KODE_PRODI}", "101")
		.replaceAll("{PROGRAM}", "UMUM")
		.replaceAll("{KODE_LEMBAGA}", "LEMBAGA");
	const withSeq = out.replace(
		/\{SEQ(?::(\d+)|(\d+))?\}/g,
		(_, colon?: string, digits?: string) => {
			const width = Math.min(
				10,
				Math.max(1, Number(colon ?? digits ?? padding)),
			);
			return String(seq).padStart(width, "0");
		},
	);
	return withSeq.replaceAll(
		"{SEQ}",
		String(seq).padStart(Math.min(10, Math.max(1, padding)), "0"),
	);
}

/** Format label: "Surat keluar · UNDANGAN" for per-kind formats. */
export function formatLabel(
	item: Pick<NumberFormat, "subject" | "kind">,
	labelOf: (code: string) => string,
): string {
	const label = labelOf(item.subject);
	return item.kind ? `${label} · ${item.kind}` : label;
}

export function subjectProblem(subject: string, kind: string): string | null {
	if (!NUMBER_SUBJECTS.some((item) => item.code === subject))
		return "Subjek penomoran tidak dikenali.";
	if (kind.trim() && /\s/.test(kind.trim()))
		return "Jenis dokumen tanpa spasi, maksimal 40 karakter.";
	if (kind.trim().length > 40) return "Jenis dokumen maksimal 40 karakter.";
	return null;
}

export function patternProblem(pattern: string): string | null {
	if (!pattern.trim()) return "Pola penomoran wajib diisi.";
	if (pattern.length > 120) return "Pola maksimal 120 karakter.";
	if (!/\{SEQ(?::\d+|\d+)?\}/.test(pattern))
		return "Pola wajib memuat {SEQ}, {SEQ:n}, atau {SEQn} agar setiap nomor unik.";
	return null;
}
