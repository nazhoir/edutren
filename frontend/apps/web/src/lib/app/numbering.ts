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
			code: "RECEIPT",
			label: "Nomor kuitansi pembayaran",
			hint: "Bawaan: KW/{TAHUN}/{BULAN}/{SEQ:5}",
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
	["{nomor}", "nomor urut sesuai panjang digit (sama dengan {SEQ})"],
	["{SEQ:4}", "nomor urut 4 digit (ganti angka sesuai panjang; {SEQ5} juga dikenali)"],
	["{kode_unit}", "kode unit/divisi/lembaga (mis. HUMAS, SMK)"],
	["{kode_surat}", "kode klasifikasi / jenis surat (mis. UND, SK)"],
	["{bulan}", "bulan 2 digit (01-12)"],
	["{bulan_romawi}", "bulan dalam angka Romawi (I-XII)"],
	["{tahun}", "tahun Masehi berjalan (4 digit)"],
	["{tanggal}", "tanggal lengkap DD-MM-YYYY"],
	["{TAHUN}", "tahun Masehi berjalan (alias huruf besar)"],
	["{TAHUN_MASUK}", "tahun masuk / TMT"],
	["{YY}", "2 digit tahun"],
	["{BULAN}", "bulan 2 digit (alias huruf besar)"],
	["{TAHUN_HIJRIAH}", "tahun Hijriah berjalan (perkiraan)"],
	["{BULAN_ROMAWI}", "bulan Romawi (alias huruf besar)"],
	["{KLASIFIKASI}", "kode klasifikasi arsip surat (bawaan PP.03)"],
	["{KODE_UNIT}", "kode unit (alias huruf besar)"],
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
	opts?: { classification?: string; unitCode?: string },
): string {
	const year = now.getUTCFullYear();
	const month = now.getUTCMonth() + 1;
	const day = now.getUTCDate();
	const monthStr = String(month).padStart(2, "0");
	const dayStr = `${String(day).padStart(2, "0")}-${monthStr}-${year}`;
	const roman = ROMAN[month - 1] ?? "I";
	const cls = opts?.classification?.trim() || "PP.03";
	const unit = opts?.unitCode?.trim() || "LEMBAGA";

	const out = pattern
		.replaceAll("{TAHUN_MASUK}", String(year))
		.replaceAll("{TAHUN_HIJRIAH}", String(year - 578))
		.replaceAll("{TAHUN}", String(year))
		.replaceAll("{tahun}", String(year))
		.replaceAll("{YY}", String(year % 100).padStart(2, "0"))
		.replaceAll("{BULAN_ROMAWI}", roman)
		.replaceAll("{bulan_romawi}", roman)
		.replaceAll("{BULAN}", monthStr)
		.replaceAll("{bulan}", monthStr)
		.replaceAll("{TANGGAL}", dayStr)
		.replaceAll("{tanggal}", dayStr)
		.replaceAll("{KLASIFIKASI}", cls)
		.replaceAll("{kode_surat}", cls)
		.replaceAll("{KODE_PRODI}", "101")
		.replaceAll("{PROGRAM}", "UMUM")
		.replaceAll("{KODE_LEMBAGA}", "LEMBAGA")
		.replaceAll("{KODE_UNIT}", unit)
		.replaceAll("{kode_unit}", unit)
		.replaceAll("{nomor}", "{SEQ}");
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
	if (!pattern.includes("{nomor}") && !/\{SEQ(?::\d+|\d+)?\}/.test(pattern))
		return "Pola wajib memuat {SEQ}, {SEQ:n}, {SEQn}, atau {nomor} agar setiap nomor unik.";
	return null;
}
