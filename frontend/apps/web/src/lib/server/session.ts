// Server-side session check for page guards. Tokens still only live in the
// HttpOnly cookie; this value is never sent to browser JavaScript.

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
	permissions?: string[];
}

/**
 * `GET /auth/me` with the access token from the cookie. `null` when the token is invalid,
 * expired, or the API cannot be reached — the caller then does **not** redirect,
 * so a stale cookie does not trigger a redirect loop (the client will try a refresh).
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
