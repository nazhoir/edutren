import { redirect } from "@sveltejs/kit";
import type { Handle } from "@sveltejs/kit/hooks";
import {
	bypassGuestRedirect,
	homeFor,
	landingAfterAuth,
	loginHref,
	routeAccess,
} from "./lib/app/routes";
import { ACCESS_COOKIE, fetchMe, REFRESH_COOKIE } from "./lib/server/session";
import { applySecurityHeaders } from "./lib/server/security-headers";

// Guard halaman di server (sebelum HTML dikirim) supaya tamu tidak melihat
// kerangka halaman terproteksi dan pengguna yang sudah masuk tidak melihat form
// masuk. Klien tetap punya guard yang sama (`+layout.svelte`) untuk navigasi SPA.
export const handle: Handle = async ({ event, resolve }) => {
	const { url, cookies } = event;
	const path = url.pathname;
	// Alias lama `/public` (F-19): halaman publik kini di akar (`/news`,
	// `/admission`, ...); tautan lama dialihkan permanen ke beranda.
	if (path === "/public" || path.startsWith("/public/")) {
		redirect(308, "/");
	}
	const access = routeAccess(path);
	const accessToken = cookies.get(ACCESS_COOKIE);
	const hasCookie = Boolean(accessToken || cookies.get(REFRESH_COOKIE));
	event.locals.sessionHint = hasCookie;

	if (access === "protected" && !hasCookie) {
		// Tanpa cookie sama sekali sesi pasti tidak ada: langsung ke /login.
		redirect(303, loginHref(path, url.search));
	}

	// Pengguna yang sudah masuk tidak perlu halaman tamu; portal (siswa/wali/guru/
	// pendaftar) tidak memakai beranda admin. Diverifikasi ke API, bukan hanya
	// keberadaan cookie, supaya cookie basi tidak memicu putaran redirect.
	if (accessToken && (access === "guest" || path === "/") && !bypassGuestRedirect(url)) {
		const me = await fetchMe(accessToken);
		if (me) {
			const target =
				access === "guest"
					? landingAfterAuth({
							next: url.searchParams.get("next"),
							active: me.active_context ?? null,
							availableCount: me.available_contexts?.length,
						})
					: homeFor(me.active_context ?? null);
			if (target !== path && target !== `${path}${url.search}`) redirect(303, target);
		}
	}

	const response = await resolve(event);
	applySecurityHeaders(response.headers);
	return response;
};
