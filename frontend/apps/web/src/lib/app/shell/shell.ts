// Page frame rules: when to use `LiveShell` (the admin sidebar) and when
// a page shows full-screen. Separate from `+layout.svelte` so it can be tested without a DOM.
//
// Two mistakes guarded here:
// - The sidebar showing during setup (no workspace yet) — previously every
//   authenticated page used the sidebar.
// - The sidebar disappearing after the workspace is created but before any module is active —
//   as a result no menu at all (catalog, users, settings) could be
//   reached without typing a URL. A chosen workspace always has the frame;
//   only the `/setup/workspace` wizard shows full-screen while there are still no modules.

import { isPublicPage } from "./publicNav";
import { routeAccess } from "./routes";

/**
 * Pages that require a session. Deny-by-default: every path other than the public
 * and guest-only lists in `routes.ts` (`ROUTE_RULES`) is treated as protected.
 */
export function isProtectedPath(path: string): boolean {
	return routeAccess(path) === "protected";
}

/** Areas that use their own layout (without the admin LiveShell). */
export function hasOwnShell(path: string): boolean {
	return (
		path === "/login" ||
		path === "/activate" ||
		path === "/forgot-password" ||
		path.startsWith("/reset-password/") ||
		path === "/setup" ||
		path === "/sso/authorize" ||
		path === "/kiosk" ||
		isPublicPage(path) ||
		path.startsWith("/sites/") ||
		path === "/teacher" ||
		path.startsWith("/teacher/") ||
		path === "/student" ||
		path.startsWith("/student/") ||
		path === "/guardian" ||
		path.startsWith("/guardian/") ||
		path === "/modules/letters/editor"
	);
}

export interface ShellState {
	path: string;
	authenticated: boolean;
	/** A workspace (Foundation/Institution) is selected; `false` during initial setup. */
	hasActiveContext: boolean;
	/** Active modules in this workspace (`session.enabledModules`). */
	enabledModules: readonly string[];
}

/**
 * The admin sidebar is used when signed in **and** there is an active workspace.
 * The `/onboarding` wizard still shows full-screen while there are no active modules, so
 * the setup stage does not get a half-done frame.
 */
export function usesAdminShell({
	path,
	authenticated,
	hasActiveContext,
	enabledModules,
}: ShellState): boolean {
	if (!authenticated) return false;
	if (hasOwnShell(path)) return false;
	if (!hasActiveContext) return false;
	// K-53 P2-3: the create-first-workspace wizard was split out to `/setup/workspace`;
	// `/onboarding` is now purely the profile & unit page, which always has the frame.
	if (path === "/setup/workspace" && enabledModules.length === 0) return false;
	return true;
}

/** The page may render: public, signed in, or session hydration not finished yet. */
export function shellAllowsView(path: string, hasSession: boolean): boolean {
	return !isProtectedPath(path) || hasSession;
}
