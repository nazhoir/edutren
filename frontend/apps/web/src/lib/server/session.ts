// Pemeriksaan sesi di sisi server untuk guard halaman. Token tetap hanya hidup di
// cookie HttpOnly; nilai ini tidak pernah dikirim ke JavaScript browser.

export const ACCESS_COOKIE = "edutren_access_token";
export const REFRESH_COOKIE = "edutren_refresh_token";

const apiBase = (
	process.env.PUBLIC_API_BASE_URL_INTERNAL ??
	process.env.PUBLIC_API_BASE_URL ??
	"http://127.0.0.1:8080/api/v1"
).replace(/\/$/, "");

export interface ServerMe {
	user_id: string;
	active_context?: { scope_type: string; role_code: string } | null;
	available_contexts?: unknown[];
}

/**
 * `GET /auth/me` dengan access token dari cookie. `null` bila token tidak sah,
 * kedaluwarsa, atau API tidak terjangkau — pemanggil lalu **tidak** mengalihkan,
 * supaya cookie basi tidak memicu putaran redirect (klien akan mencoba refresh).
 */
export async function fetchMe(accessToken: string): Promise<ServerMe | null> {
	try {
		const response = await fetch(`${apiBase}/auth/me`, {
			headers: {
				authorization: `Bearer ${accessToken}`,
				"x-client-platform": "web",
			},
			signal: AbortSignal.timeout(3000),
		});
		if (!response.ok) return null;
		const body = (await response.json()) as { data?: ServerMe };
		return body.data ?? null;
	} catch {
		return null;
	}
}
