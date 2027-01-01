// Names of related rows for the real UI: `*_id` columns are shown as names, not UUIDs.
// Rendering a name asks for exactly that row; what one render asks for goes out as one request
// per table. Fails silently, so a list still shows when this role may not read the relation.
import { SvelteMap, SvelteSet } from "svelte/reactivity";
import { session } from "#lib";
import type { Row } from "../../shared/core/index";
import { titleOf } from "../../shared/schema/titles";
import {
	referenceEndpointForTable,
	rowEndpointForTable,
	staffReadEndpointForTable,
} from "../adapter";
import { tableModule } from "../capabilities";

/** Most ids one `/refs` request names, and the largest page of a list. */
const PAGE = 100;
/** Pages read from a list without a `/refs` entry before rows are fetched one by one. */
const MAX_PAGES = 5;
const MAX_SINGLE = 25;

/** Table -> id -> row. Reactive, so cells update when loading finishes. */
const known = new SvelteMap<string, SvelteMap<string, Row>>();
/** Ids asked for but not requested yet. */
const wanted = new Map<string, Set<string>>();
/** Ids already requested, so a row that cannot be read is not asked for again. */
const asked = new Set<string>();
/** Ids whose request has ended, with or without a name. */
const settled = new SvelteSet<string>();
/** Tables whose list was already read. */
const listed = new Set<string>();
let timer: ReturnType<typeof setTimeout> | undefined;
let generation = 0;
let loading = 0;

type ListBody = {
	data?: Row[] | { items?: Row[] };
	meta?: { next_cursor?: string | null };
};

const itemsOf = (body: ListBody): Row[] =>
	Array.isArray(body.data) ? body.data : (body.data?.items ?? []);

function keep(table: string, rows: Row[]) {
	const map = known.get(table) ?? new SvelteMap<string, Row>();
	for (const row of rows) if (row?.id != null) map.set(String(row.id), row);
	if (!known.has(table)) known.set(table, map);
}

async function load(table: string, ids: string[]): Promise<void> {
	const current = generation;
	const store = (rows: Row[]) => {
		if (current === generation) keep(table, rows);
	};
	// Tables of modules that are not installed cannot be read (403).
	const owner = tableModule(table);
	if (owner && !session.enabledModules.includes(owner)) return;

	const reference = referenceEndpointForTable(table);
	if (reference) {
		for (let at = 0; at < ids.length; at += PAGE) {
			const part = ids.slice(at, at + PAGE).join(",");
			store(
				itemsOf(
					await session.client.apiList<ListBody>(reference, `ids=${part}`),
				),
			);
		}
		return;
	}

	const base = staffReadEndpointForTable(table);
	if (!base) return;
	const missing = () => ids.filter((id) => !known.get(table)?.has(id));
	if (!listed.has(table)) {
		listed.add(table);
		let cursor: string | null | undefined;
		for (let page = 0; page < MAX_PAGES; page += 1) {
			const body = await session.client.apiList<ListBody>(
				base,
				`limit=${PAGE}${cursor ? `&cursor=${cursor}` : ""}`,
			);
			if (current !== generation) return;
			store(itemsOf(body));
			cursor = body.meta?.next_cursor;
			if (!cursor || missing().length === 0) break;
		}
	}
	const single = rowEndpointForTable(table);
	if (!single) return;
	await Promise.all(
		missing()
			.slice(0, MAX_SINGLE)
			.map((id) =>
				session.client
					.apiGet<{ data?: Row }>(single, id)
					.then((body) => body.data && store([body.data]))
					.catch(() => undefined),
			),
	);
}

function flush() {
	timer = undefined;
	const current = generation;
	for (const [table, ids] of wanted) {
		// Optional relation: when it cannot be read, the cell shows its short id.
		loading += 1;
		void load(table, [...ids])
			.catch(() => undefined)
			.then(() => {
				loading -= 1;
				if (current !== generation) return;
				for (const id of ids) settled.add(`${table}:${id}`);
			});
	}
	wanted.clear();
}

/**
 * A text with names in it, once those names are read: a question to the user must not show
 * ids. Waits a moment at most, as some names may not be readable by this role.
 */
export async function withNames(text: () => string): Promise<string> {
	let said = text();
	for (let wait = 0; wait < 30 && (timer || loading); wait += 1) {
		await new Promise((done) => setTimeout(done, 50));
		said = text();
	}
	return said;
}

/** Name of a row in the table; `null` until it is loaded, which asking for it starts. */
export function relationLabel(
	table: string | undefined,
	id: unknown,
): string | null {
	if (!table || id === null || id === undefined || id === "") return null;
	const key = String(id);
	const row = known.get(table)?.get(key);
	if (row)
		return typeof row.label === "string" && row.label
			? row.label
			: titleOf(table, row, relationLabel);
	if (!asked.has(`${table}:${key}`)) {
		asked.add(`${table}:${key}`);
		const ids = wanted.get(table) ?? new Set<string>();
		wanted.set(table, ids.add(key));
		timer ??= setTimeout(flush, 0);
	}
	return null;
}

/** True while a name is still on its way, so a cell can wait instead of flashing the id. */
export function relationPending(
	table: string | undefined,
	id: unknown,
): boolean {
	if (!table || id === null || id === undefined || id === "") return false;
	return !known.get(table)?.has(String(id)) && !settled.has(`${table}:${id}`);
}

/** Clear the cache so labels are fresh after a write, context switch, or logout. */
export function invalidateRelationLabels(): void {
	generation += 1;
	clearTimeout(timer);
	timer = undefined;
	wanted.clear();
	asked.clear();
	settled.clear();
	listed.clear();
	known.clear();
}
