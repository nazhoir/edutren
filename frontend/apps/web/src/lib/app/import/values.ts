// One spreadsheet cell → the value the API expects, or a message the user can act on.

import { coerceValue } from "../data/form";
import type { ImportColumn } from "./columns";
import { normalizeText, type ReferenceMatch } from "./references";
import type { ReadCell } from "./xlsx";

export type CellResult = { value: unknown } | { error: string };

export interface CellContext {
	/** Finds a row of the given table by the text in the cell. */
	reference: (table: string, text: string) => ReferenceMatch;
}

const MONTHS = [
	["januari", "january", "jan"],
	["februari", "february", "feb", "peb"],
	["maret", "march", "mar"],
	["april", "apr"],
	["mei", "may"],
	["juni", "june", "jun"],
	["juli", "july", "jul"],
	["agustus", "august", "agu", "ags", "agt", "aug"],
	["september", "sept", "sep"],
	["oktober", "october", "okt", "oct"],
	["november", "nopember", "nov", "nop"],
	["desember", "december", "des", "dec"],
];

const pad = (n: number, width = 2) => String(n).padStart(width, "0");

function isoDate(year: number, month: number, day: number): string | null {
	const date = new Date(Date.UTC(year, month - 1, day));
	const real =
		year >= 1900 &&
		year <= 2200 &&
		date.getUTCMonth() === month - 1 &&
		date.getUTCDate() === day;
	return real ? `${pad(year, 4)}-${pad(month)}-${pad(day)}` : null;
}

/** Excel's day number → date and minutes since midnight. */
export function fromSerial(serial: number): { date: string; minutes: number } {
	const days = Math.floor(serial);
	const minutes = Math.round((serial - days) * 1440);
	const date = new Date(
		Date.UTC(1899, 11, 30) + days * 86_400_000 + minutes * 60_000,
	);
	return { date: date.toISOString().slice(0, 10), minutes: minutes % 1440 };
}

function parseDateText(text: string): string | null {
	const iso = /^(\d{4})-(\d{1,2})-(\d{1,2})(?:[T ].*)?$/.exec(text);
	if (iso) return isoDate(+iso[1], +iso[2], +iso[3]);
	const local = /^(\d{1,2})[/\-. ](\d{1,2})[/\-. ](\d{4})$/.exec(text);
	if (local) return isoDate(+local[3], +local[2], +local[1]);
	const named = /^(\d{1,2})[\s-]+([a-z]+)\.?[\s-]+(\d{4})$/i.exec(text);
	if (!named) return null;
	const month = MONTHS.findIndex((names) =>
		names.includes(named[2].toLowerCase()),
	);
	return month < 0 ? null : isoDate(+named[3], month + 1, +named[1]);
}

function parseDate(cell: ReadCell): string | null {
	if (typeof cell.value === "number") {
		// A bare small number is a year or a typo, not a day count.
		if (!cell.date && cell.value < 10_000) return null;
		return cell.value >= 1 && cell.value < 110_000
			? fromSerial(cell.value).date
			: null;
	}
	return parseDateText(String(cell.value).trim());
}

function parseMinutes(cell: ReadCell): number | null {
	if (typeof cell.value === "number") {
		if (cell.value < 0) return null;
		const fraction = cell.value % 1;
		// 7.3 typed as a number is "07.30" to the user, not a part of a day.
		return cell.date || cell.value < 1
			? Math.round(fraction * 1440) % 1440
			: null;
	}
	const match = /^(\d{1,2})[:.](\d{2})(?::\d{2})?$/.exec(
		String(cell.value).trim(),
	);
	if (!match || +match[1] > 23 || +match[2] > 59) return null;
	return +match[1] * 60 + +match[2];
}

const clock = (minutes: number) =>
	`${pad(Math.floor(minutes / 60))}:${pad(minutes % 60)}`;

/** Numbers as typed in Indonesia (`1.500.000`, `7,5`) or by Excel (`1500000`). */
export function parseNumber(text: string, decimals: boolean): number | null {
	let clean = text.replace(/\s|rp\.?/gi, "").replace(/,-$/, "");
	const dot = clean.lastIndexOf(".");
	const comma = clean.lastIndexOf(",");
	if (dot >= 0 && comma >= 0) {
		const thousands = dot > comma ? "," : ".";
		clean = clean.split(thousands).join("").replace(",", ".");
	} else if (
		/^-?\d{1,3}(\.\d{3})+$/.test(clean) &&
		(!decimals || clean.split(".").length > 2)
	) {
		clean = clean.replace(/\./g, "");
	} else if (
		/^-?\d{1,3}(,\d{3})+$/.test(clean) &&
		(!decimals || clean.split(",").length > 2)
	) {
		clean = clean.replace(/,/g, "");
	} else {
		clean = clean.replace(",", ".");
	}
	return /^-?\d+(\.\d+)?$/.test(clean) ? Number(clean) : null;
}

/** The cell as the user sees it, for the preview and the correction file. */
export function cellText(cell: ReadCell | undefined): string {
	if (!cell) return "";
	if (typeof cell.value === "boolean") return cell.value ? "Ya" : "Tidak";
	return String(cell.value).trim();
}

const YES = new Set([
	"ya",
	"y",
	"yes",
	"true",
	"1",
	"aktif",
	"benar",
	"v",
	"✓",
]);
const NO = new Set([
	"tidak",
	"t",
	"tdk",
	"n",
	"no",
	"false",
	"0",
	"nonaktif",
	"salah",
	"-",
]);

export function convertCell(
	column: ImportColumn,
	cell: ReadCell,
	context: CellContext,
): CellResult {
	const text = cellText(cell);
	switch (column.kind) {
		case "date": {
			const value = parseDate(cell);
			return value
				? { value }
				: {
						error:
							"Tanggal tidak dikenali. Tulis hari/bulan/tahun, mis. 31/12/2010.",
					};
		}
		case "time": {
			const minutes = parseMinutes(cell);
			if (minutes === null) return { error: "Tulis jam seperti 07:30." };
			return { value: column.minutes ? minutes : clock(minutes) };
		}
		case "datetime": {
			let date: string | null = null;
			let minutes: number | null = 0;
			if (typeof cell.value === "number") {
				if (cell.date) ({ date, minutes } = fromSerial(cell.value));
			} else {
				const parts =
					/^(.*?\d{4}|\d{4}-\d{1,2}-\d{1,2})(?:[T ,]+(\d{1,2}[:.]\d{2}.*))?$/.exec(
						text,
					);
				date = parts ? parseDateText(parts[1]) : null;
				if (parts?.[2]) minutes = parseMinutes({ value: parts[2] });
			}
			// The institution's time zone is WIB, the same as the form.
			return date && minutes !== null
				? {
						value: new Date(`${date}T${clock(minutes)}:00+07:00`).toISOString(),
					}
				: {
						error:
							"Tanggal atau jam tidak dikenali. Tulis seperti 31/12/2026 07:30.",
					};
		}
		case "integer":
		case "decimal":
		case "money": {
			const number =
				typeof cell.value === "number"
					? cell.value
					: parseNumber(text, column.kind === "decimal");
			if (number === null || cell.date) return { error: "Isi dengan angka." };
			if (column.kind !== "decimal" && !Number.isInteger(number)) {
				return { error: "Isi dengan angka bulat." };
			}
			if (column.min !== undefined && number < column.min) {
				return { error: `Nilai paling kecil ${column.min}.` };
			}
			if (column.max !== undefined && number > column.max) {
				return { error: `Nilai paling besar ${column.max}.` };
			}
			if (!Number.isSafeInteger(Math.trunc(number) * 100)) {
				return { error: "Angka terlalu besar." };
			}
			// The API stores money in cents, the user writes rupiah.
			return { value: column.kind === "money" ? number * 100 : number };
		}
		case "boolean": {
			const key = normalizeText(text);
			if (YES.has(key)) return { value: true };
			if (NO.has(key)) return { value: false };
			return { error: "Isi Ya atau Tidak." };
		}
		case "choice": {
			const key = normalizeText(text);
			const option =
				column.options?.find((o) => normalizeText(o.label) === key) ??
				column.options?.find((o) => normalizeText(o.value) === key);
			if (!option) {
				const known = (column.options ?? []).map((o) => o.label);
				return {
					error:
						known.length <= 6
							? `"${text}" tidak dikenal. Pilih: ${known.join(", ")}.`
							: `"${text}" tidak ada di lembar Referensi.`,
				};
			}
			return {
				value: column.field
					? coerceValue(column.field, option.value)
					: option.value,
			};
		}
		case "reference": {
			const match = context.reference(column.ref ?? "", text);
			if ("id" in match) return { value: match.id };
			return {
				error:
					match.problem === "ambiguous"
						? `Ada beberapa data bernama "${text}". Salin nama lengkapnya dari lembar Referensi.`
						: `"${text}" belum terdaftar. Tambahkan datanya dulu, atau pilih dari lembar Referensi.`,
			};
		}
		case "list":
			return {
				value: text
					.split(/[,;\n]/)
					.map((item) => item.trim())
					.filter(Boolean),
			};
		default: {
			if (cell.date) {
				return {
					error:
						"Excel mengubah isian ini menjadi tanggal. Ubah format sel menjadi Teks lalu ketik ulang.",
				};
			}
			if (typeof cell.value === "number" && Math.abs(cell.value) >= 1e15) {
				return {
					error:
						"Excel membulatkan angka panjang ini. Ubah format sel menjadi Teks lalu ketik ulang.",
				};
			}
			if (column.pattern && !new RegExp(column.pattern).test(text)) {
				return { error: column.patternMessage ?? "Format isian tidak sesuai." };
			}
			if (column.maxLength && text.length > column.maxLength) {
				return { error: `Maksimal ${column.maxLength} karakter.` };
			}
			return { value: text };
		}
	}
}
