// Objects the database keeps as JSON, read and edited as labelled text.
import {
	autoDateId,
	columnLabel,
	ENUM_LABELS,
	rupiah,
} from "../../shared/core/index";
import type { PartDef } from "../../shared/core/types";

type Obj = Record<string, unknown>;

export function asObject(value: unknown): Obj {
	return value && typeof value === "object" && !Array.isArray(value)
		? (value as Obj)
		: {};
}

const plain = (value: unknown) =>
	["string", "number", "boolean"].includes(typeof value);

// ------------------------------------------------------------------ reading

export interface Line {
	label: string | null;
	text: string;
	/** Set instead of `text` when the value holds more labelled values. */
	lines?: Line[];
}

const KEY_LABELS: Record<string, string> = {
	correct: "Jawaban benar",
	left: "Pernyataan",
	right: "Pasangan",
};

function keyLabel(key: string, parts: PartDef[]): string {
	return (
		parts.find((part) => part.name === key)?.label ??
		KEY_LABELS[key] ??
		columnLabel(key)
	);
}

function plainText(key: string, value: unknown): string {
	if (typeof value === "boolean") return value ? "Ya" : "Tidak";
	if (/_minor$/.test(key)) return rupiah(value);
	const text = String(value);
	if (/^\d{4}-\d{2}-\d{2}(T.*)?$/.test(text)) return autoDateId(text);
	if (/^[0-9a-f]{8}-[0-9a-f-]{27}$/i.test(text)) return `${text.slice(0, 8)}…`;
	// Short codes such as an answer letter mean something else elsewhere in the app.
	return /^[A-Z][A-Z0-9_]{2,}$/.test(text) ? (ENUM_LABELS[text] ?? text) : text;
}

/** Any stored value as labelled lines; empty values are left out. */
export function describe(
	value: unknown,
	parts: PartDef[] = [],
	key = "",
): Line[] {
	if (value === null || value === undefined || value === "") return [];
	if (plain(value)) return [{ label: null, text: plainText(key, value) }];
	if (Array.isArray(value)) {
		if (value.every(plain)) {
			const text = value.map((item) => plainText(key, item)).join(", ");
			return text ? [{ label: null, text }] : [];
		}
		return value.flatMap((item, index) => {
			const lines = describe(item, parts, key);
			return lines.length ? [{ label: `${index + 1}`, text: "", lines }] : [];
		});
	}
	// The database does not keep the order of keys, so named parts follow the form.
	const place = (name: string) => {
		const index = parts.findIndex((part) => part.name === name);
		return index < 0 ? parts.length : index;
	};
	const entries = Object.entries(value as Obj).sort(
		([a], [b]) => place(a) - place(b),
	);
	return entries.flatMap(([name, item]) => {
		const lines = describe(item, parts, name);
		if (!lines.length) return [];
		const label = keyLabel(name, parts);
		const only = lines[0];
		return lines.length === 1 && only?.label === null
			? [{ label, text: only.text }]
			: [{ label, text: "", lines }];
	});
}

/** The same value on one line, for places with no room for a list. */
export function objectText(value: unknown, parts: PartDef[] = []): string {
	const join = (lines: Line[]): string =>
		lines
			.map(({ label, text, lines: nested }) => {
				const body = nested ? join(nested) : text;
				return label === null ? body : `${label}: ${body}`;
			})
			.join("; ");
	return join(describe(value, parts)) || "–";
}

// ------------------------------------------------------------------ fixed parts

/** Text a text field can hold, or `null` for nested data that must stay untouched. */
export function editableText(value: unknown): string | null {
	if (value === null || value === undefined) return "";
	if (plain(value)) return String(value);
	if (Array.isArray(value) && value.every(plain)) return value.join("\n");
	return null;
}

/** Writes one part back. Lists stay lists, and every other key is kept. */
export function withText(object: Obj, key: string, text: string): Obj {
	const { [key]: before, ...rest } = object;
	if (text === "") return rest;
	return {
		...object,
		[key]: Array.isArray(before) ? text.split("\n") : text,
	};
}

/** What is saved: trimmed, without parts that were left empty. */
export function cleanParts(value: unknown): Obj {
	const out: Obj = {};
	for (const [key, item] of Object.entries(asObject(value))) {
		if (typeof item === "string") {
			if (item.trim()) out[key] = item.trim();
		} else if (Array.isArray(item) && item.every(plain)) {
			const kept = item.filter((entry) => String(entry).trim());
			if (kept.length) out[key] = kept;
		} else if (item !== null && item !== undefined) out[key] = item;
	}
	return out;
}

// ------------------------------------------------------------------ free pairs

export interface Pair {
	label: string;
	value: string;
	/** Nested data this form cannot show as text; saved back as it was. */
	kept?: unknown;
}

/** A form holds rows while they are typed; the stored value is an object. */
export function toPairs(value: unknown): Pair[] {
	if (Array.isArray(value)) return value as Pair[];
	return Object.entries(asObject(value)).map(([label, item]) => {
		const text = editableText(item);
		return text === null || Array.isArray(item)
			? { label, value: "", kept: item }
			: { label, value: text };
	});
}

export function fromPairs(value: unknown): Obj {
	const out: Obj = {};
	for (const pair of toPairs(value)) {
		const label = pair.label.trim();
		const text = pair.value.trim();
		if (!label) continue;
		if (pair.kept !== undefined) out[label] = pair.kept;
		else if (text)
			out[label] = String(Number(text)) === text ? Number(text) : text;
	}
	return out;
}

export function pairsProblem(value: unknown): string | null {
	const pairs = toPairs(value);
	const nameless = pairs.findIndex((p) => !p.label.trim() && p.value.trim());
	if (nameless >= 0) return `Baris ${nameless + 1} belum diberi nama.`;
	const names = pairs.map((p) => p.label.trim().toLowerCase()).filter(Boolean);
	const twice = names.find((name, index) => names.indexOf(name) !== index);
	return twice
		? `"${pairs.find((p) => p.label.trim().toLowerCase() === twice)?.label.trim()}" tertulis dua kali.`
		: null;
}
