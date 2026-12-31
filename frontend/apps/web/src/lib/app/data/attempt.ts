// One key for every try of the same request, so the server records it once and answers a repeat
// with its first reply. Without it, trying again after a lost reply would record it twice.
import { randomUuid } from "@edutren/api-client";

/** Returns the key for a body; it changes only when the body does. */
export function attemptKeys(): (body: string) => string {
	let last = { body: "", key: "" };
	return (body) => {
		if (!last.key || last.body !== body)
			last = { body, key: randomUuid() };
		return last.key;
	};
}
