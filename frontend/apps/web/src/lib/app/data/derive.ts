// Values a form can work out from what was just typed, so nobody types the same thing twice.
// They are only a start: a derived value follows its source until the user changes it.

import type { TypedField } from "./form";

/**
 * Birth date and gender as written in a NIK: six digits of the region, then the birth date as
 * DDMMYY, with 40 added to the day for women.
 */
export function bornFromNik(
	nik: unknown,
	today = new Date(),
): { birth_date: string; gender: "L" | "P" } | null {
	const match = /^\d{6}(\d\d)(\d\d)(\d\d)\d{4}$/.exec(String(nik ?? "").trim());
	if (!match) return null;
	const [coded, month, short] = match.slice(1).map(Number) as [
		number,
		number,
		number,
	];
	const day = coded > 40 ? coded - 40 : coded;
	const year = (short > today.getUTCFullYear() % 100 ? 1900 : 2000) + short;
	const date = new Date(Date.UTC(year, month - 1, day));
	if (date.getUTCMonth() !== month - 1 || date.getUTCDate() !== day)
		return null;
	return {
		birth_date: date.toISOString().slice(0, 10),
		gender: coded > 40 ? "P" : "L",
	};
}

/** Words that say nothing about which one it is. */
const FILLER = new Set(["dan", "di", "ke", "dari", "untuk", "yang", "bin"]);

/** A short code for a name: `Laboratorium Komputer 2` -> `LK2`, `Matematika` -> `MAT`. */
export function codeFrom(name: unknown): string {
	const words = String(name ?? "")
		.normalize("NFKD")
		.replace(/[\u0300-\u036f'’`]/g, "")
		.toUpperCase()
		.split(/[^A-Z0-9]+/)
		.filter((word) => word && !FILLER.has(word.toLowerCase()));
	if (words.length === 1) {
		const word = words[0] as string;
		return /\d/.test(word) ? word.slice(0, 8) : word.slice(0, 3);
	}
	return words
		.map((word) =>
			// Numbers and roman class names tell two of the same kind apart.
			/^(\d+|[IVX]+)$/.test(word) ? word : (word[0] as string),
		)
		.join("")
		.slice(0, 12);
}

/** The address of a title: `Tentang Kami` -> `tentang-kami`. */
export function slugFrom(title: unknown): string {
	return String(title ?? "")
		.normalize("NFKD")
		.replace(/[\u0300-\u036f]/g, "")
		.toLowerCase()
		.replace(/[^a-z0-9]+/g, "-")
		.replace(/^-+|-+$/g, "")
		.slice(0, 60)
		.replace(/-+$/, "");
}

const AS = {
	code: codeFrom,
	slug: slugFrom,
	same: (value: unknown) => value,
	workday: (value: unknown) => value !== "LIBUR",
} as const;

/** What the value of `name` says about the other fields of this form. */
export function derivedFrom(
	fields: TypedField[],
	name: string,
	value: unknown,
	isNew: boolean,
): Record<string, unknown> {
	const out: Record<string, unknown> = {};
	if (name === "nik") Object.assign(out, bornFromNik(value));
	if (!isNew) return out;
	for (const { name: target, from } of fields) {
		if (!from) continue;
		const sources = [from.field].flat();
		const source = sources.find((one) => fields.some((f) => f.name === one));
		if (source === name) {
			const worked = AS[from.as](value);
			out[target] = worked === "" ? null : (worked ?? null);
		}
	}
	return out;
}
