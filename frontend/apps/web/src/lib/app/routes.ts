// Web page access classes and the landing target after signing in. Shared
// by the server guard (`hooks.server.ts`) and the client guard (`+layout.svelte`) so
// the two never disagree.
//
// - `public`    : can be opened without login (guest home, institution site, document
//                 verification, PPDB, news, repository, journals, careers).
// - `guest`     : guests only (sign in, activation, initial setup, PPDB registration). Users
//                 who are already signed in are redirected to their work area.
// - `protected` : everything else. Deny-by-default: new pages automatically need a session.

export type RouteAccess = "public" | "guest" | "protected";

/** The minimal context fields needed to decide the work area. */
export interface ContextLike {
	scope_type: string;
	role_code: string;
}

/**
 * Access rules per prefix; the longest prefix wins. `/` only matches exactly.
 * `/public` is an old alias: `hooks.server.ts` redirects it (308) to `/`.
 */
export const ROUTE_RULES: readonly (readonly [string, RouteAccess])[] = [
	["/login", "guest"],
	["/activate", "guest"],
	["/setup", "guest"],
	// K-53 P2-3: wizard step 2 (create the first workspace) is only for users
	// who are already signed in — after `/setup` creates the instance admin account.
	["/setup/workspace", "protected"],
	["/admission/register", "guest"],
	["/admission/status", "protected"],
	["/admission", "public"],
	["/sites", "public"],
	["/verify", "public"],
	["/news", "public"],
	["/repository", "public"],
	["/journals", "public"],
	["/public", "public"],
	// The API proxy enforces its own authentication.
	["/api", "public"],
] as const;

const SORTED_RULES = [...ROUTE_RULES].sort((a, b) => b[0].length - a[0].length);

export function matchesPrefix(path: string, prefix: string): boolean {
	return path === prefix || path.startsWith(`${prefix}/`);
}

/** Aset statis (`/favicon.png`, `/robots.txt`) tidak pernah dijaga. */
function isAssetPath(path: string): boolean {
	const last = path.slice(path.lastIndexOf("/") + 1);
	return path.startsWith("/_app/") || /\.[a-z0-9]{2,12}$/i.test(last);
}

export function routeAccess(path: string): RouteAccess {
	if (path === "/" || path === "") return "public";
	if (isAssetPath(path)) return "public";
	for (const [prefix, access] of SORTED_RULES) {
		if (matchesPrefix(path, prefix)) return access;
	}
	return "protected";
}

export const isGuestOnlyPath = (path: string) => routeAccess(path) === "guest";
export const isPublicPath = (path: string) => routeAccess(path) === "public";

/** Work area: decides the home page and the `next` boundary that may be targeted. */
export type Area = "admin" | "teacher" | "student" | "guardian" | "applicant";

const AREA_PREFIXES: readonly (readonly [string, Area])[] = [
	["/teacher", "teacher"],
	["/student", "student"],
	["/guardian", "guardian"],
	["/admission/status", "applicant"],
];

/** Account pages (not workspace pages) that may be opened from any area. */
const ACCOUNT_PREFIXES = ["/profile", "/notifications", "/sso"];

export function areaOfPath(path: string): Area {
	for (const [prefix, area] of AREA_PREFIXES) {
		if (matchesPrefix(path, prefix)) return area;
	}
	return "admin";
}

export function areaFor(ctx: ContextLike | null | undefined): Area {
	if (!ctx) return "admin";
	if (ctx.scope_type === "STUDENT") return "student";
	if (ctx.scope_type === "GUARDIAN") return "guardian";
	const role = ctx.role_code.toUpperCase();
	if (role === "PPDB_APPLICANT") return "applicant";
	if (role === "TEACHER" || role === "GURU") return "teacher";
	// Old aliases of portal roles in an institution context.
	if (role === "STUDENT" || role === "SISWA") return "student";
	if (role === "GUARDIAN" || role === "WALI") return "guardian";
	return "admin";
}

const AREA_HOME: Record<Area, string> = {
	admin: "/",
	teacher: "/teacher",
	student: "/student",
	guardian: "/guardian",
	applicant: "/admission/status",
};

/** Home of the active context's work area. Without a context: `/` (pick/create a workspace). */
export function homeFor(ctx: ContextLike | null | undefined): string {
	return AREA_HOME[areaFor(ctx)];
}

/**
 * Normalize `?next=`: only relative paths on the same origin. Rejects `//host`,
 * `/\host`, schemes (`javascript:`), control characters, and guest-only pages
 * (prevents the `/login?next=/login` loop).
 */
export function safeNext(raw: string | null | undefined): string | null {
	if (!raw) return null;
	const value = raw;
	if (!value.startsWith("/") || value.startsWith("//")) return null;
	// biome-ignore lint/suspicious/noControlCharactersInRegex: memang menolak karakter kontrol.
	if (/[\\\u0000-\u001f\u007f]/.test(value)) return null;
	let parsed: URL;
	try {
		parsed = new URL(value, "http://edutren.invalid");
	} catch {
		return null;
	}
	if (parsed.origin !== "http://edutren.invalid") return null;
	if (routeAccess(parsed.pathname) === "guest") return null;
	return `${parsed.pathname}${parsed.search}${parsed.hash}`;
}

/** `next` is only used when it is in the active context's area (or an account/public page). */
export function nextAllowedFor(
	next: string,
	ctx: ContextLike | null | undefined,
): boolean {
	const path = next.split(/[?#]/, 1)[0] ?? next;
	if (ACCOUNT_PREFIXES.some((prefix) => matchesPrefix(path, prefix)))
		return true;
	if (routeAccess(path) === "public") return true;
	const target = areaOfPath(path);
	const own = areaFor(ctx);
	if (target === own) return true;
	// Staff (admin/teacher) may move between staff areas; portals stay in their area.
	return (
		(own === "admin" || own === "teacher") &&
		(target === "admin" || target === "teacher")
	);
}

/** Destination once the session is proven valid (sign-in, activation, SSO ticket, context switch). */
export function landingAfterAuth(input: {
	next?: string | null;
	active?: ContextLike | null;
	availableCount?: number;
}): string {
	const next = safeNext(input.next);
	const active = input.active ?? null;
	if (next && nextAllowedFor(next, active)) return next;
	if (!active && input.availableCount === 0) return "/setup/workspace";
	return homeFor(active);
}

/** A `/login` URL that brings the user back to the current page. */
export function loginHref(path: string, search = ""): string {
	const next = safeNext(`${path}${search}`);
	return next && next !== "/"
		? `/login?next=${encodeURIComponent(next)}`
		: "/login";
}

/**
 * Guest pages that still open with a session: SSO ticket exchange
 * (`/login?ticket=`) and activation links (`/activate?token=`) — the invited account can
 * differ from the signed-in account; the page offers to sign out first.
 */
export function bypassGuestRedirect(url: {
	pathname: string;
	searchParams: { has(name: string): boolean };
}): boolean {
	if (url.pathname === "/login" && url.searchParams.has("ticket")) return true;
	if (url.pathname === "/activate" && url.searchParams.has("token"))
		return true;
	return false;
}
