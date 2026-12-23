import { session } from "#lib";
import { normalizeProfile, printable, type PrintProfile } from "./profile";

let cached: { workspace: string; profile: PrintProfile } | null = null;

/**
 * Print profile of the active workspace (`GET /api/v1/print-profile`), cached per
 * workspace for the page session. Any signed-in member may read it.
 */
export async function loadPrintProfile(force = false): Promise<PrintProfile> {
	return printable(await loadEditableProfile(force));
}

/** The same profile with the sample letterhead lines, for the form that fills them in. */
export async function loadEditableProfile(force = false): Promise<PrintProfile> {
	const workspace = session.activeContext?.id ?? "";
	const name = session.activeContext?.workspace_name ?? "";
	if (!force && cached && cached.workspace === workspace) return cached.profile;
	let value: unknown = null;
	try {
		const res = await session.client.api<{ value: unknown }>("/print-profile");
		value = res?.value ?? null;
	} catch {
		// Printing still works with the defaults when the profile cannot be read.
		value = null;
	}
	const profile = normalizeProfile(value, name);
	cached = { workspace, profile };
	return profile;
}

export function rememberPrintProfile(profile: PrintProfile): void {
	cached = { workspace: session.activeContext?.id ?? "", profile };
}
