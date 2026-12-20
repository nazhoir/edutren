import type { RequestHandler } from "./$types";

// Proksi /api/v1/* ke API internal supaya browser cukup memakai origin yang sama
// (tanpa CORS dan tanpa URL API yang terpatri saat build).
const apiBase = (
	process.env.PUBLIC_API_BASE_URL_INTERNAL ??
	process.env.PUBLIC_API_BASE_URL ??
	"http://127.0.0.1:8080/api/v1"
).replace(/\/$/, "");
// Rute ini dipasang di /api, jadi buang suffix /api/v1 dari basis lalu pasang /api.
const apiRoot = apiBase.endsWith("/api/v1")
	? apiBase.slice(0, -"/api/v1".length)
	: apiBase;

// Token hanya hidup di cookie HttpOnly; JavaScript tidak pernah menerimanya.
const ACCESS_COOKIE = "edutren_access_token";
const REFRESH_COOKIE = "edutren_refresh_token";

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

// Domain cookie bersama untuk mode subdomain; backend tetap sumber kebenarannya.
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
		// Pendaftaran mandiri PPDB/PMB langsung menerbitkan sesi pendaftar.
		"v1/auth/ppdb-register",
		"v1/setup",
		// Tiket login IdP eksternal ditukar menjadi cookie sesi web.
		"v1/public/sso/upstreams/redeem",
		// Verifikasi MFA juga menerbitkan sesi.
		"v1/auth/mfa/verify",
	].includes(path);
	const isRefresh = path === "v1/auth/refresh";
	const isLogout = path === "v1/auth/logout";

	// Cookie sesi ikut terkirim otomatis; permintaan lintas origin harus ditolak (CSRF).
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

	const headers = new Headers();
	request.headers.forEach((value, name) => {
		if (!skipRequest.has(name)) headers.set(name, value);
	});
	if (!headers.has("authorization")) {
		const access = cookies.get(ACCESS_COOKIE);
		if (access) headers.set("authorization", `Bearer ${access}`);
	}
	// IP asli dari soket proksi; jangan percaya nilai yang dikirim browser.
	headers.set("x-forwarded-for", getClientAddress());
	headers.delete("x-real-ip");

	let body: BodyInit | undefined;
	if (isRefresh) {
		// Refresh token diambil dari cookie HttpOnly, bukan dari JavaScript.
		body = JSON.stringify({ refresh_token: cookies.get(REFRESH_COOKIE) ?? "" });
		headers.set("content-type", "application/json");
	} else if (request.method !== "GET" && request.method !== "HEAD") {
		body = request.body ?? undefined;
	}

	const response = await fetch(`${apiRoot}/api/${path}${url.search}`, {
		method: request.method,
		headers,
		body,
		duplex: "half",
	} as RequestInit);

	const out = new Headers();
	response.headers.forEach((value, name) => {
		if (!skipResponse.has(name)) out.set(name, value);
	});

	if (isLogout) {
		// Cookie tetap dihapus walau logout ditolak (mis. access token sudah kedaluwarsa),
		// supaya pengguna tidak terjebak dengan sesi mati.
		const domain = await cookieDomain(url.hostname);
		cookies.delete(ACCESS_COOKIE, { path: "/", domain });
		cookies.delete(REFRESH_COOKIE, { path: "/", domain });
		return new Response(response.body, {
			status: response.status,
			headers: out,
		});
	}

	if (issuesToken && response.ok) {
		const domain = await cookieDomain(url.hostname);
		const scope = {
			path: "/",
			httpOnly: true,
			sameSite: "lax" as const,
			secure: url.protocol === "https:",
			domain,
		};
		const payload = (await response.json()) as {
			data?: { access_token?: string; refresh_token?: string };
		};
		const data = payload.data;
		if (data?.access_token) {
			cookies.set(ACCESS_COOKIE, data.access_token, {
				...scope,
				maxAge: 15 * 60,
			});
		}
		if (data?.refresh_token) {
			cookies.set(REFRESH_COOKIE, data.refresh_token, {
				...scope,
				maxAge: 30 * 24 * 60 * 60,
			});
		}
		// Jangan pernah mengirim token ke JavaScript. Hanya kunci yang memang ada
		// yang dikosongkan: `GET /api/v1/setup` juga lewat daftar ini dan tidak
		// memuat token.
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
