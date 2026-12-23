// Rows other data can point at (classes, employees, …), written by name in the spreadsheet.

export interface ReferenceOption {
	id: string;
	/** The text to write in the cell; unique within its list. */
	label: string;
	hint: string;
}

export interface ReferenceList {
	table: string;
	title: string;
	options: ReferenceOption[];
	/** Why the list is empty or incomplete. */
	problem?: string;
}

const TITLE_KEYS = [
	"full_name",
	"person_name",
	"name",
	"title",
	"label",
	"holder_name",
	"subject",
	"code",
	"barcode",
	"invoice_number",
	"journal_number",
	"registration_number",
];

const HINT_KEYS = ["hint", "code", "nis", "member_number", "isbn", "sku"];

function firstText(row: Record<string, unknown>, keys: string[]): string {
	for (const key of keys) {
		const value = row[key];
		if (value !== null && value !== undefined && String(value).trim() !== "") {
			return String(value).trim();
		}
	}
	return "";
}

/** Row title from the available identity columns. */
export function rowTitle(row: Record<string, unknown>): string {
	return firstText(row, TITLE_KEYS) || `#${String(row.id).slice(0, 8)}`;
}

/** Text compared without regard to case and repeated spaces. */
export function normalizeText(text: string): string {
	return text.normalize("NFKC").trim().replace(/\s+/g, " ").toLowerCase();
}

/** Name every row uniquely: rows sharing a name get their number, or a piece of their id. */
export function referenceOptions(
	rows: Record<string, unknown>[],
): ReferenceOption[] {
	const plain = rows.map((row) => {
		const label = rowTitle(row).replace(/\s+/g, " ");
		const hint = firstText(row, HINT_KEYS);
		return { id: String(row.id), label, hint: hint === label ? "" : hint };
	});
	const tally = (labels: string[]) => {
		const counts = new Map<string, number>();
		for (const label of labels.map(normalizeText)) {
			counts.set(label, (counts.get(label) ?? 0) + 1);
		}
		return counts;
	};
	const names = tally(plain.map((option) => option.label));
	const hinted = plain.map((option) =>
		(names.get(normalizeText(option.label)) ?? 0) > 1 && option.hint
			? { ...option, label: `${option.label} (${option.hint})` }
			: option,
	);
	const final = tally(hinted.map((option) => option.label));
	return hinted.map((option) =>
		(final.get(normalizeText(option.label)) ?? 0) > 1
			? { ...option, label: `${option.label} [${option.id.slice(-6)}]` }
			: option,
	);
}

export type ReferenceMatch =
	{ id: string } | { problem: "unknown" | "ambiguous" };

/** Finds rows by their label, or by their code when only one row has it. */
export function referenceMatcher(
	options: ReferenceOption[],
): (text: string) => ReferenceMatch {
	const byLabel = new Map(options.map((o) => [normalizeText(o.label), o.id]));
	const loose = new Map<string, Set<string>>();
	const add = (key: string, id: string) => {
		const ids = loose.get(key) ?? new Set<string>();
		loose.set(key, ids.add(id));
	};
	for (const option of options) {
		add(
			normalizeText(option.label.replace(/ (\([^()]*\)|\[[^[\]]*\])$/, "")),
			option.id,
		);
		// Only codes identify a row; a hint such as a job title does not.
		if (/\d/.test(option.hint) || /^[A-Z][A-Z0-9_-]*$/.test(option.hint)) {
			add(normalizeText(option.hint), option.id);
		}
	}
	return (text) => {
		const key = normalizeText(text);
		const exact = byLabel.get(key);
		if (exact) return { id: exact };
		const ids = loose.get(key);
		if (!ids) return { problem: "unknown" };
		return ids.size === 1 ? { id: [...ids][0] } : { problem: "ambiguous" };
	};
}
