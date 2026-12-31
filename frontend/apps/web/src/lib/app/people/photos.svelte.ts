// Profile photos by person. Screens ask for one at a time; the requests of one moment go to the
// server together. Links live for ten minutes, so they are asked for again a little earlier.
import { SvelteMap } from "svelte/reactivity";
import { session } from "#lib";

const FRESH_MS = 8 * 60 * 1000;
const PER_REQUEST = 100;

interface Entry {
	url: string | null;
	at: number;
}

const known = new SvelteMap<string, Entry>();
const waiting = new Set<string>();
const ownPeople = new Map<string, Promise<string | null>>();

const contextId = () => session.activeContext?.id ?? "";
/** A membership belongs to one account, so another account on this device sees none of these. */
const keyOf = (personId: string) => `${contextId()}:${personId}`;

async function flush() {
	const context = contextId();
	const ids = [...waiting];
	waiting.clear();
	for (let start = 0; start < ids.length; start += PER_REQUEST) {
		const part = ids.slice(start, start + PER_REQUEST);
		let found: Record<string, string> = {};
		try {
			found = await session.client.personPhotos(part);
		} catch {
			// Initials are shown instead; a photo is never worth an error message.
		}
		for (const id of part) {
			known.set(`${context}:${id}`, { url: found[id] ?? null, at: Date.now() });
		}
	}
}

/** Ask for a photo that is not here yet. Call it from an effect; `photoOf` shows the answer. */
export function wantPhoto(personId: string | null | undefined): void {
	if (!personId || !contextId()) return;
	const entry = known.get(keyOf(personId));
	if (entry && Date.now() - entry.at < FRESH_MS) return;
	if (waiting.has(personId)) return;
	if (waiting.size === 0) setTimeout(() => void flush(), 0);
	waiting.add(personId);
}

export function photoOf(personId: string | null | undefined): string | null {
	return personId ? (known.get(keyOf(personId))?.url ?? null) : null;
}

/** After a change, every avatar of this person follows. */
export function setPhoto(personId: string, url: string | null): void {
	known.set(keyOf(personId), { url, at: Date.now() });
}

/** After a review or removal elsewhere: ask the server which photo counts now. */
export function reloadPhoto(personId: string): void {
	known.delete(keyOf(personId));
	wantPhoto(personId);
}

/** The person this account belongs to in the active workspace; asked for once. */
export function ownPersonId(): Promise<string | null> {
	const account = `${session.userId ?? ""}:${contextId()}`;
	let asked = ownPeople.get(account);
	if (!asked) {
		asked = session.client.ownPerson().then(
			(person) => person?.id ?? null,
			() => {
				ownPeople.delete(account);
				return null;
			},
		);
		ownPeople.set(account, asked);
	}
	return asked;
}
