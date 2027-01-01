import { redirect } from "@sveltejs/kit";
import type { Handle } from "@sveltejs/kit/hooks";
import {
	bypassGuestRedirect,
	homeFor,
	landingAfterAuth,
	loginHref,
	routeAccess,
} from "./lib/app/shell/routes";
import { activeToken, fetchMe, REFRESH_COOKIE } from "./lib/server/session";
import { applySecurityHeaders } from "./lib/server/security-headers";

// Server-side page guard (before HTML is sent) so guests do not see the
// skeleton of protected pages and signed-in users do not see the login
// form. The client keeps the same guard (`+layout.svelte`) for SPA navigation.
export const handle: Handle = async ({ event, resolve }) => {
	const { url, cookies } = event;
	const path = url.pathname;
	// Old `/public` alias (F-19): public pages now live at the root (`/news`,
	// `/admission`, ...); old links are permanently redirected to the home page.
	if (path === "/public" || path.startsWith("/public/")) {
		redirect(308, "/");
	}
	const access = routeAccess(path);
	const accessToken = activeToken(cookies);
	const hasCookie = Boolean(accessToken || cookies.get(REFRESH_COOKIE));
	event.locals.sessionHint = hasCookie;

	if (access === "protected" && !hasCookie) {
		// With no cookie at all there is certainly no session: go straight to /login.
		redirect(303, loginHref(path, url.search));
	}

	// Signed-in users do not need guest pages; portals (student/guardian/teacher/
	// applicant) do not use the admin home. Verified against the API, not just the
	// presence of a cookie, so a stale cookie does not trigger a redirect loop.
	if (
		accessToken &&
		(access === "guest" || path === "/") &&
		!bypassGuestRedirect(url)
	) {
		const me = await fetchMe(accessToken);
		if (me) {
			const active = me.active_context
				? { ...me.active_context, permissions: me.permissions }
				: null;
			const target =
				access === "guest"
					? landingAfterAuth({
							next: url.searchParams.get("next"),
							active,
							availableCount: me.available_contexts?.length,
						})
					: homeFor(active);
			if (target !== path && target !== `${path}${url.search}`)
				redirect(303, target);
		}
	}

	const response = await resolve(event);
	applySecurityHeaders(response.headers);
	return response;
};
