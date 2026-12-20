// Format tampilan: uang dari kolom *_minor (sen), tanggal Indonesia, angka.
import { DAY_NAMES, enumLabel } from "./labels";

const MONTHS_SHORT = [
	"Jan",
	"Feb",
	"Mar",
	"Apr",
	"Mei",
	"Jun",
	"Jul",
	"Agu",
	"Sep",
	"Okt",
	"Nov",
	"Des",
];
const MONTHS_LONG = [
	"Januari",
	"Februari",
	"Maret",
	"April",
	"Mei",
	"Juni",
	"Juli",
	"Agustus",
	"September",
	"Oktober",
	"November",
	"Desember",
];

const numberFmt = new Intl.NumberFormat("id-ID");
const decimalFmt = new Intl.NumberFormat("id-ID", { maximumFractionDigits: 2 });

export function rupiah(minor: unknown, opts: { sign?: boolean } = {}): string {
	if (minor === null || minor === undefined || minor === "") return "—";
	const value = Number(minor);
	if (!Number.isFinite(value)) return "—";
	const negative = value < 0;
	const abs = Math.abs(value);
	const whole = Math.floor(abs / 100);
	const cents = abs % 100;
	const text = `Rp ${numberFmt.format(whole)}${cents ? `,${String(cents).padStart(2, "0")}` : ""}`;
	if (negative) return `−${text}`;
	return opts.sign && value > 0 ? `+${text}` : text;
}

/** Rupiah ringkas untuk kartu statistik: Rp 12,5 jt. */
export function rupiahShort(minor: unknown): string {
	const value = Number(minor ?? 0) / 100;
	const abs = Math.abs(value);
	if (abs >= 1_000_000_000)
		return `Rp ${decimalFmt.format(value / 1_000_000_000)} M`;
	if (abs >= 1_000_000) return `Rp ${decimalFmt.format(value / 1_000_000)} jt`;
	if (abs >= 1_000) return `Rp ${decimalFmt.format(value / 1_000)} rb`;
	return `Rp ${numberFmt.format(value)}`;
}

export function num(value: unknown): string {
	if (value === null || value === undefined || value === "") return "—";
	const n = Number(value);
	return Number.isFinite(n) ? decimalFmt.format(n) : String(value);
}

export function toDate(value: unknown): Date | null {
	if (value === null || value === undefined || value === "") return null;
	if (value instanceof Date) return value;
	const text = String(value);
	const date = /^\d{4}-\d{2}-\d{2}$/.test(text)
		? new Date(`${text}T00:00:00+07:00`)
		: new Date(text);
	return Number.isNaN(date.getTime()) ? null : date;
}

function wib(date: Date): Date {
	// Tampilkan dalam WIB (UTC+7) terlepas dari zona peramban.
	return new Date(date.getTime() + 7 * 3600_000);
}

export function dateId(
	value: unknown,
	style: "short" | "long" = "short",
): string {
	const date = toDate(value);
	if (!date) return "—";
	const d = wib(date);
	const months = style === "long" ? MONTHS_LONG : MONTHS_SHORT;
	return `${d.getUTCDate()} ${months[d.getUTCMonth()]} ${d.getUTCFullYear()}`;
}

function islamic(value: unknown, opts: Intl.DateTimeFormatOptions): string {
	const date = toDate(value);
	if (!date) return "—";
	try {
		return new Intl.DateTimeFormat("id-ID-u-ca-islamic", {
			timeZone: "Asia/Jakarta",
			...opts,
		}).format(date);
	} catch {
		return "—";
	}
}

/** Tanggal Hijriah lengkap, mis. "2 Rajab 1448 H" (untuk pondok/diniyah). */
export function hijriDateId(
	value: unknown,
	style: "short" | "long" = "long",
): string {
	return islamic(value, { day: "numeric", month: style, year: "numeric" });
}

/** Angka Hijriah ringkas untuk sel kalender: "2 Raj." */
export function hijriDayId(value: unknown): string {
	return islamic(value, { day: "numeric", month: "short" });
}

/** Bulan & tahun Hijriah untuk judul kalender: "Rajab 1448 H". */
export function hijriMonthId(value: unknown): string {
	return islamic(value, { month: "long", year: "numeric" });
}

export function dayDateId(value: unknown): string {
	const date = toDate(value);
	if (!date) return "—";
	const d = wib(date);
	return `${DAY_NAMES[d.getUTCDay()]}, ${dateId(date, "long")}`;
}

export function timeId(value: unknown): string {
	const date = toDate(value);
	if (!date) return "—";
	const d = wib(date);
	return `${String(d.getUTCHours()).padStart(2, "0")}.${String(d.getUTCMinutes()).padStart(2, "0")}`;
}

export function dateTimeId(value: unknown): string {
	const date = toDate(value);
	if (!date) return "—";
	return `${dateId(date)}, ${timeId(date)}`;
}

/** Tanggal panjang tanpa hari: "18 Desember 2026" (berita, pengumuman, situs). */
export function dateLongId(value: unknown): string {
	return dateId(value, "long");
}

/** Tanggal panjang + jam WIB singkat: "18 Desember 2026, 14.05". */
export function dateTimeShortId(value: unknown): string {
	const date = toDate(value);
	if (!date) return "—";
	return `${dateId(date, "long")}, ${timeId(date)}`;
}

/**
 * Tampilan waktu ISO untuk tabel generik: tanggal panjang bila tengah malam,
 * selain itu tanggal + jam:menit. Pengganti `new Date(v).toLocaleString`.
 */
export function autoDateId(value: unknown): string {
	const date = toDate(value);
	if (!date) return String(value ?? "");
	const d = wib(date);
	if (d.getUTCHours() === 0 && d.getUTCMinutes() === 0)
		return dateId(date, "long");
	return `${dateId(date, "long")}, ${String(d.getUTCHours()).padStart(2, "0")}.${String(d.getUTCMinutes()).padStart(2, "0")}`;
}

/** "3 hari lalu", "dalam 2 jam" relatif terhadap waktu sekarang. */
export function relative(value: unknown, now: Date = new Date()): string {
	const date = toDate(value);
	if (!date) return "—";
	const diff = date.getTime() - now.getTime();
	const abs = Math.abs(diff);
	const minute = 60_000;
	const hour = 60 * minute;
	const day = 24 * hour;
	let text: string;
	if (abs < minute) return "baru saja";
	if (abs < hour) text = `${Math.round(abs / minute)} menit`;
	else if (abs < day) text = `${Math.round(abs / hour)} jam`;
	else if (abs < 30 * day) text = `${Math.round(abs / day)} hari`;
	else if (abs < 365 * day) text = `${Math.round(abs / (30 * day))} bulan`;
	else text = `${Math.round(abs / (365 * day))} tahun`;
	return diff < 0 ? `${text} lalu` : `dalam ${text}`;
}

export function minutesToClock(value: unknown): string {
	const n = Number(value);
	if (!Number.isFinite(n)) return "—";
	return `${String(Math.floor(n / 60)).padStart(2, "0")}.${String(n % 60).padStart(2, "0")}`;
}

export function daysBetween(a: unknown, b: unknown): number {
	const da = toDate(a);
	const db = toDate(b);
	if (!da || !db) return 0;
	return Math.round((db.getTime() - da.getTime()) / 86_400_000);
}

export function isoDate(date: Date): string {
	const d = wib(date);
	return `${d.getUTCFullYear()}-${String(d.getUTCMonth() + 1).padStart(2, "0")}-${String(d.getUTCDate()).padStart(2, "0")}`;
}

export function addDays(date: Date, days: number): Date {
	return new Date(date.getTime() + days * 86_400_000);
}

/** NIK dimasker untuk pengguna tanpa izin lihat penuh: 3201••••••••0004. */
export function maskNik(value: unknown): string {
	const text = String(value ?? "");
	if (text.length < 8) return text || "—";
	return `${text.slice(0, 4)}${"•".repeat(text.length - 8)}${text.slice(-4)}`;
}

export function initials(name: unknown): string {
	const parts = String(name ?? "")
		.replace(/[^A-Za-zÀ-ÿ' ]/g, " ")
		.split(/\s+/)
		.filter((p) => p.length > 1 && !/^(S|M|A|Dr|Drs|Hj|H|Ir)$/i.test(p));
	return (
		(parts[0]?.[0] ?? "?").toUpperCase() + (parts[1]?.[0] ?? "").toUpperCase()
	);
}

export function bool(value: unknown): string {
	return value ? "Ya" : "Tidak";
}

export function plural(count: number, noun: string): string {
	return `${numberFmt.format(count)} ${noun}`;
}

export function fileSize(bytes: number): string {
	if (bytes < 1024) return `${bytes} B`;
	if (bytes < 1024 * 1024) return `${decimalFmt.format(bytes / 1024)} KB`;
	return `${decimalFmt.format(bytes / (1024 * 1024))} MB`;
}

export function fileName(key: unknown): string {
	const text = String(key ?? "");
	if (text.startsWith("data:")) {
		const ext = /^data:[^/]+\/([^;,]+)/.exec(text)?.[1] ?? "bin";
		return `berkas-terunggah.${ext}`;
	}
	return text.split("/").pop() || "—";
}

export function periodLabel(value: unknown): string {
	const text = String(value ?? "");
	const m = /^(\d{4})-(\d{2})$/.exec(text);
	if (m) return `${MONTHS_LONG[Number(m[2]) - 1]} ${m[1]}`;
	return text || "—";
}

export { enumLabel };
