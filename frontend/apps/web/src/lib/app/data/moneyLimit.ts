// Amounts that cannot be more than what is left, like the balance of a wallet: said under the input,
// and checked once more before the form is sent.
import { rupiah } from "../../shared/core/format";
import type { LimitOf, MoneyLimit } from "../../shared/core/types";

/** Message for an amount over its limit. */
export function overLimit(
	value: unknown,
	limit: MoneyLimit | null,
): string | null {
	return limit && Number(value ?? 0) > limit.minor
		? `Melebihi ${limit.label.toLowerCase()} ${rupiah(limit.minor)}.`
		: null;
}

/**
 * Message per amount that is over its limit. A limit that cannot be read keeps nobody from
 * sending: the server checks it too.
 */
export async function limitProblems(
	fields: { name: string; limit?: LimitOf }[],
	values: Record<string, unknown>,
): Promise<Record<string, string>> {
	const found = await Promise.all(
		fields.map(async ({ name, limit }) => {
			if (!limit) return null;
			try {
				const problem = overLimit(values[name], await limit.read(values));
				return problem ? ([name, problem] as const) : null;
			} catch {
				return null;
			}
		}),
	);
	return Object.fromEntries(found.filter((entry) => entry !== null));
}
