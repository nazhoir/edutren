// Relation label cache for the real UI: *_id columns are shown as names/codes, not UUIDs.
// One list request per table (small limit), then id -> label. Fails silently so
// the list still shows even when this role may not read the relation.
import { SvelteMap } from "svelte/reactivity";
import { session } from "#lib";
import { readEndpointForTable } from "./adapter";
import { tableModule } from "./capabilities";

const LIMIT = 500;
const TITLE_KEYS = [
	"full_name",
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
	"transfer_number",
	"period",
];

/** Map table -> (id -> label). Reactive so cells update when loading finishes. */
export const relationMaps = new SvelteMap<string, SvelteMap<string, string>>();
/** Tables already requested (prevents repeated requests). */
const requested = new Set<string>();
let cacheGeneration = 0;

function labelOf(row: Record<string, unknown>): string {
	for (const key of TITLE_KEYS) {
		const value = row[key];
		if (value !== null && value !== undefined && String(value).trim() !== "") {
			return String(value);
		}
	}
	return String(row.id ?? "").slice(0, 8);
}

async function fetchLabels(table: string, gen: number): Promise<void> {
	const map = new SvelteMap<string, string>();
	relationMaps.set(table, map);
	// Tables of modules that are not installed cannot be read (403); skip them
	// without a request so the console stays clean and cells still show a short id.
	const owner = tableModule(table);
	if (owner && !session.enabledModules.includes(owner)) return;
	// Relation labels may come from the direct route or the generic `/rows` path.
	const base = readEndpointForTable(table);
	if (!base) return;
	try {
		const qs = new URLSearchParams({ limit: String(LIMIT) });
		const body = await session.client.apiList<{
			data?: unknown[] | { items?: unknown[] };
		}>(base, qs.toString());
		if (gen !== cacheGeneration) return;
		const list = Array.isArray(body.data)
			? body.data
			: (body.data?.items ?? []);
		for (const row of list as Record<string, unknown>[]) {
			if (row?.id != null) map.set(String(row.id), labelOf(row));
		}
	} catch {
		// optional relation: the cell shows a short id
	}
}

/** Ensure the relation table is loaded; safe to call repeatedly. */
export function ensureRelationLabels(tables: Iterable<string>): void {
	const gen = cacheGeneration;
	for (const table of new Set(tables)) {
		if (!table || requested.has(table)) continue;
		requested.add(table);
		void fetchLabels(table, gen);
	}
}

/** Label of an id in the table; `null` when not loaded yet. */
export function relationLabel(
	table: string | undefined,
	id: unknown,
): string | null {
	if (!table || id === null || id === undefined || id === "") return null;
	return relationMaps.get(table)?.get(String(id)) ?? null;
}

/** Clear the cache so labels are fresh after a write, context switch, or logout. */
export function invalidateRelationLabels(): void {
	cacheGeneration += 1;
	relationMaps.clear();
	requested.clear();
}
