// Print-only details of a letter (attachment line, signer role and name) that have no
// column in the letters table. Kept on this device per workspace, keyed by letter id, so
// the editor and the print panel of a saved letter show the same values.

const MAX_ENTRIES = 300;

export interface LetterPrintMeta {
	attachment?: string;
	signerRole?: string;
	signerName?: string;
}

function key(workspace: string): string {
	return `edutren-letter-meta:${workspace}`;
}

function readAll(workspace: string): Record<string, LetterPrintMeta> {
	try {
		const raw = localStorage.getItem(key(workspace));
		const parsed = raw ? (JSON.parse(raw) as unknown) : null;
		return parsed && typeof parsed === "object" && !Array.isArray(parsed)
			? (parsed as Record<string, LetterPrintMeta>)
			: {};
	} catch {
		return {};
	}
}

export function loadLetterMeta(workspace: string, letterId: string): LetterPrintMeta {
	const entry = readAll(workspace)[letterId];
	if (!entry || typeof entry !== "object") return {};
	const text = (value: unknown) => (typeof value === "string" ? value.slice(0, 200) : undefined);
	return {
		attachment: text(entry.attachment),
		signerRole: text(entry.signerRole),
		signerName: text(entry.signerName),
	};
}

export function saveLetterMeta(workspace: string, letterId: string, meta: LetterPrintMeta): void {
	const all = readAll(workspace);
	delete all[letterId];
	all[letterId] = meta;
	const ids = Object.keys(all);
	for (const old of ids.slice(0, Math.max(0, ids.length - MAX_ENTRIES))) delete all[old];
	try {
		localStorage.setItem(key(workspace), JSON.stringify(all));
	} catch {
		// Storage can be full or blocked; printing still works with the defaults.
	}
}
