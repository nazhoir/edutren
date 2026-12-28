// Cash at the till: what goes back to the buyer, and the amounts a buyer is likely to hand over.

/** Rupiah notes, in cents. */
const NOTES = [5_000, 10_000, 20_000, 50_000, 100_000].map((note) => note * 100);

/** Negative while it is not enough; `null` when nothing was filled in. */
export const changeFor = (total: number, received: number | null): number | null =>
	received === null ? null : received - total;

/** The next round amounts above the total, smallest first. */
export function likelyCash(total: number, most = 3): number[] {
	if (total <= 0) return [];
	const rounded = NOTES.map((note) => Math.ceil(total / note) * note);
	return [...new Set(rounded)]
		.filter((amount) => amount > total)
		.sort((a, b) => a - b)
		.slice(0, most);
}
