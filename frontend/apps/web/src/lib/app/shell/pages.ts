// Reading a keyset list to its end. The server caps one page at 100 rows whatever `limit` says,
// so anything that counts, sums, or searches a list must follow the cursor.

export interface PageOf<T> {
	items: T[];
	next?: string | null;
}

/** Rows a search or a summary reads before it asks the user to go on. */
export const DEEP_ROWS = 1000;

/** Follows the cursor until the list ends or `max` rows are read. */
export async function everyPage<T>(
	load: (cursor?: string) => Promise<PageOf<T>>,
	max: number,
	from?: string | null,
): Promise<{ items: T[]; next: string | null }> {
	const items: T[] = [];
	let cursor = from ?? undefined;
	do {
		const page = await load(cursor);
		items.push(...page.items);
		// A cursor that does not move would never end.
		cursor = page.next && page.next !== cursor ? page.next : undefined;
	} while (cursor && items.length < max);
	return { items, next: cursor ?? null };
}
