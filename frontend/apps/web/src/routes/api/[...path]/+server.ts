import { safeClientAddress } from "../../../lib/server/client-address";
import { isNativeApp } from "../../../lib/server/native-client";
import {
	ACCESS_COOKIE,
	ACTING_COOKIE,
	activeToken,
	REFRESH_COOKIE,
} from "../../../lib/server/session";
import type { RequestHandler } from "./$types";

// Proxy /api/v1/* to the internal API so the browser can just use the same origin
// (no CORS and no API URL baked in at build time).
const apiBase = (
	process.env.PUBLIC_API_BASE_URL_INTERNAL ??
	process.env.PUBLIC_API_BASE_URL ??
	"http://127.0.0.1:8080/api/v1"
).replace(/\/$/, "");
// This route is mounted at /api, so drop the /api/v1 suffix from the base and then append /api.
const apiRoot = apiBase.endsWith("/api/v1")
	? apiBase.slice(0, -"/api/v1".length)
	: apiBase;

// The workspace that is open. A renewed session has to stay in it: otherwise the next save of
// someone with two institutions would land in the other one.
const WORKSPACE_COOKIE = "edutren_workspace";
// The browser's own id, so a sign-in from a device the account never used is recognised.
const DEVICE_COOKIE = "edutren_device";
const DEVICE_DAYS = 400;
const ACTING_HOURS = 12;

const skipRequest = new Set([
	"host",
	"connection",
	"content-length",
	"accept-encoding",
]);
const skipResponse = new Set([
	"content-encoding",
	"content-length",
	"transfer-encoding",
	"connection",
]);

// The shared cookie domain for subdomain mode; the backend stays the source of truth.
async function cookieDomain(host: string): Promise<string | undefined> {
	try {
		const res = await fetch(
			`${apiRoot}/api/v1/public/domain-cookie?host=${encodeURIComponent(host)}`,
		);
		const json = (await res.json()) as {
			data?: { cookie_domain?: string | null };
		};
		return json.data?.cookie_domain ?? undefined;
	} catch {
		return undefined;
	}
}

export const fallback: RequestHandler = async ({
	request,
	params,
	url,
	cookies,
	getClientAddress,
}) => {
	const path = params.path ?? "";
	const issuesToken = [
		"v1/auth/login",
		"v1/auth/refresh",
		"v1/auth/switch-context",
		"v1/auth/activate",
		"v1/auth/register",
		// PPDB/PMB self-registration issues an applicant session immediately.
		"v1/auth/ppdb-register",
		"v1/setup",
		// Tiket login IdP eksternal ditukar menjadi cookie sesi web.
		"v1/public/sso/upstreams/redeem",
		// MFA verification also issues a session.
		"v1/auth/mfa/verify",
		"v1/auth/impersonations",
	].includes(path);
	const native = isNativeApp(request.headers);
	const isRefresh = path === "v1/auth/refresh" && !native;
	const isLogout = path === "v1/auth/logout" && !native;
	// An administrator works in someone else's account; their own cookies wait untouched.
	const acting = !native && Boolean(cookies.get(ACTING_COOKIE));
	const startsVisit = path === "v1/auth/impersonations";
	const leaveVisit = async () =>
		cookies.delete(ACTING_COOKIE, {
			path: "/",
			domain: await cookieDomain(url.hostname),
		});

	// Session cookies are sent automatically; cross-origin requests must be rejected (CSRF).
	if (request.method !== "GET" && request.method !== "HEAD") {
		const origin = request.headers.get("origin");
		if (origin && origin !== url.origin) {
			return new Response(
				JSON.stringify({
					error: {
						code: "CSRF_ORIGIN_MISMATCH",
						message: "Permintaan lintas origin ditolak.",
					},
				}),
				{ status: 403, headers: { "content-type": "application/json" } },
			);
		}
	}

	if (isRefresh && acting) {
		// A visit is never renewed. Renewing here would bring back the administrator's own session,
		// and the request that failed would be sent again in their name.
		await leaveVisit();
		return new Response(
			JSON.stringify({
				error: {
					code: "IMPERSONATION_ENDED",
					message:
						"Waktu masuk sebagai pengguna lain sudah berakhir. Anda kembali ke akun sendiri.",
				},
			}),
			{ status: 401, headers: { "content-type": "application/json" } },
		);
	}

	const headers = new Headers();
	request.headers.forEach((value, name) => {
		if (!skipRequest.has(name)) headers.set(name, value);
	});
	if (native) {
		// The app proves itself with its own token, never with a cookie its HTTP client kept.
		headers.delete("cookie");
	} else if (!headers.has("authorization")) {
		const access = activeToken(cookies);
		if (access) headers.set("authorization", `Bearer ${access}`);
	}
	// The real IP from the proxy socket; do not trust values sent by the browser.
	const clientAddress = safeClientAddress(getClientAddress);
	if (clientAddress) {
		headers.set("x-forwarded-for", clientAddress);
	} else {
		headers.delete("x-forwarded-for");
	}
	headers.delete("x-real-ip");

	let body: BodyInit | undefined;
	if (isRefresh) {
		// The refresh token is taken from the HttpOnly cookie, not from JavaScript.
		const workspace = cookies.get(WORKSPACE_COOKIE) ?? "";
		body = JSON.stringify({
			refresh_token: cookies.get(REFRESH_COOKIE) ?? "",
			membership_id: /^[0-9a-f-]{36}$/i.test(workspace) ? workspace : null,
		});
		headers.set("content-type", "application/json");
	} else if (request.method !== "GET" && request.method !== "HEAD") {
		body = request.body ?? undefined;
	}

	if (!native) {
		headers.delete("x-device-id");
		if (issuesToken && !startsVisit) {
			const known = cookies.get(DEVICE_COOKIE) ?? "";
			const device = /^[0-9a-f-]{36}$/i.test(known)
				? known
				: crypto.randomUUID();
			cookies.set(DEVICE_COOKIE, device, {
				path: "/",
				httpOnly: true,
				sameSite: "lax",
				secure: url.protocol === "https:",
				maxAge: DEVICE_DAYS * 24 * 60 * 60,
			});
			headers.set("x-device-id", device);
		}
	}

	const response = await fetch(`${apiRoot}/api/${path}${url.search}`, {
		method: request.method,
		headers,
		body,
		duplex: "half",
		// The browser has to follow a redirect itself; the return address of a sign-in provider
		// ends in one, and followed here the user would stay on that address.
		redirect: "manual",
	} as RequestInit);

	const out = new Headers();
	response.headers.forEach((value, name) => {
		if (!skipResponse.has(name)) out.set(name, value);
	});

	if (path === "v1/auth/impersonations/stop" || (isLogout && acting)) {
		// Left even when the server refuses: the visit may have ended by itself.
		await leaveVisit();
		return new Response(response.body, {
			status: response.status,
			headers: out,
		});
	}

	if (isLogout) {
		// The cookie is still deleted even when logout is rejected (e.g. the access token already expired),
		// so users are not stuck with a dead session.
		const domain = await cookieDomain(url.hostname);
		cookies.delete(ACCESS_COOKIE, { path: "/", domain });
		cookies.delete(REFRESH_COOKIE, { path: "/", domain });
		cookies.delete(WORKSPACE_COOKIE, { path: "/", domain });
		return new Response(response.body, {
			status: response.status,
			headers: out,
		});
	}

	if (issuesToken && response.ok && !native) {
		const domain = await cookieDomain(url.hostname);
		const scope = {
			path: "/",
			httpOnly: true,
			sameSite: "lax" as const,
			secure: url.protocol === "https:",
			domain,
		};
		const payload = (await response.json()) as {
			data?: {
				access_token?: string;
				refresh_token?: string;
				active_context?: { id?: string } | null;
			};
		};
		const data = payload.data;
		const inVisit =
			startsVisit || (acting && path === "v1/auth/switch-context");
		if (inVisit) {
			if (data?.access_token) {
				cookies.set(ACTING_COOKIE, data.access_token, {
					...scope,
					maxAge: ACTING_HOURS * 60 * 60,
				});
			}
		} else if (acting) {
			// Someone signed in anew: that session counts, not the visit.
			cookies.delete(ACTING_COOKIE, { path: "/", domain });
		}
		if (data?.access_token && !inVisit) {
			cookies.set(ACCESS_COOKIE, data.access_token, {
				...scope,
				maxAge: 15 * 60,
			});
		}
		if (data?.refresh_token && !inVisit) {
			cookies.set(REFRESH_COOKIE, data.refresh_token, {
				...scope,
				maxAge: 30 * 24 * 60 * 60,
			});
		}
		if (data?.access_token && !inVisit && data.active_context?.id) {
			cookies.set(WORKSPACE_COOKIE, data.active_context.id, {
				...scope,
				maxAge: 30 * 24 * 60 * 60,
			});
		}
		// Never send tokens to JavaScript. Only keys that actually exist
		// are cleared: `GET /api/v1/setup` also goes through this list and holds
		// no tokens.
		if (data) {
			if ("access_token" in data) data.access_token = "";
			if ("refresh_token" in data) data.refresh_token = "";
		}
		return new Response(JSON.stringify(payload), {
			status: response.status,
			headers: out,
		});
	}

	return new Response(response.body, { status: response.status, headers: out });
};
