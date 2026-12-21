import * as SecureStore from "expo-secure-store";

const baseUrl = (process.env.EXPO_PUBLIC_API_BASE_URL ?? "http://localhost:8080/api/v1").replace(
  /\/$/,
  "",
);

const TOKEN_KEY = "edutren_access_token";
const REFRESH_KEY = "edutren_refresh_token";

export class ApiError extends Error {
  constructor(
    readonly status: number,
    readonly code: string,
    message: string,
  ) {
    super(message);
  }
}

export async function getToken(): Promise<string | null> {
  return SecureStore.getItemAsync(TOKEN_KEY);
}

// Tokens only live in the device's secure storage; the refresh token is stored too
// so the 30-day session does not force a new login every 15 minutes.
export async function setToken(token: string | null, refreshToken?: string | null): Promise<void> {
  if (token) await SecureStore.setItemAsync(TOKEN_KEY, token);
  else await SecureStore.deleteItemAsync(TOKEN_KEY);
  if (refreshToken) await SecureStore.setItemAsync(REFRESH_KEY, refreshToken);
  else if (!token) await SecureStore.deleteItemAsync(REFRESH_KEY);
}

async function renewSession(): Promise<boolean> {
  const refreshToken = await SecureStore.getItemAsync(REFRESH_KEY);
  if (!refreshToken) return false;
  try {
    const response = await fetch(`${baseUrl}/auth/refresh`, {
      method: "POST",
      headers: { "Content-Type": "application/json", "X-Client-Platform": "android" },
      body: JSON.stringify({ refresh_token: refreshToken }),
    });
    if (!response.ok) {
      await setToken(null);
      return false;
    }
    const body = (await response.json()) as {
      data?: { access_token: string; refresh_token: string };
    };
    if (!body.data) return false;
    await setToken(body.data.access_token, body.data.refresh_token);
    return true;
  } catch {
    return false;
  }
}

export interface MetaResponse<T> {
  notModified: boolean;
  data: T | null;
  etag: string | null;
}

export async function requestMeta<T>(
  path: string,
  init: RequestInit = {},
  etag?: string | null,
): Promise<MetaResponse<T>> {
  const send = async (): Promise<Response> => {
    const token = await getToken();
    const headers = new Headers(init.headers);
    headers.set("Content-Type", "application/json");
    headers.set("X-Client-Platform", "android");
    if (token) headers.set("Authorization", `Bearer ${token}`);
    if (etag) headers.set("If-None-Match", etag);
    return fetch(`${baseUrl}${path}`, { ...init, headers });
  };

  let response = await send();
  // 15-minute access token; try once with the refreshed token before giving up.
  const isAuthEntry = /^\/auth\/(login|register|refresh|logout)$/.test(path);
  if (response.status === 401 && !isAuthEntry && (await renewSession())) {
    response = await send();
  }
  const responseEtag = response.headers.get("ETag");
  if (response.status === 304) {
    return { notModified: true, data: null, etag: responseEtag ?? etag ?? null };
  }
  const body = (await response.json().catch(() => null)) as
    | { data?: T; error?: { code: string; message: string } }
    | null;
  if (!response.ok) {
    const error = body?.error;
    throw new ApiError(
      response.status,
      error?.code ?? "HTTP_ERROR",
      error?.message ?? "Permintaan gagal.",
    );
  }
  return { notModified: false, data: (body?.data ?? null) as T | null, etag: responseEtag };
}

export async function request<T>(path: string, init: RequestInit = {}): Promise<T> {
  const result = await requestMeta<T>(path, init);
  return result.data as T;
}

/** JSON publik tanpa amplop `ApiResponse` (mis. JWKS OIDC). */
export async function fetchPublicJson<T>(path: string): Promise<T> {
  const response = await fetch(`${baseUrl}${path}`, {
    headers: { "X-Client-Platform": "android" },
  });
  if (!response.ok) {
    throw new ApiError(response.status, "HTTP_ERROR", "Permintaan gagal.");
  }
  return (await response.json()) as T;
}

export function post<T>(path: string, payload: unknown): Promise<T> {
  return request<T>(path, { method: "POST", body: JSON.stringify(payload) });
}

// Revoke the session on the server and then delete the device tokens; stays clean even when offline.
export async function logout(): Promise<void> {
  try {
    await post("/auth/logout", {});
  } catch {
    // The token may already be expired; storage must still be cleared.
  }
  await setToken(null);
}

export function list<T>(path: string): Promise<T[]> {
  return request<T[]>(path);
}

interface SsoTokenResponse {
  access_token: string;
  refresh_token?: string;
}

// The OIDC token endpoint uses form-urlencoded, not JSON.
export async function exchangeSsoCode(input: {
  code: string;
  redirectUri: string;
  clientId: string;
  codeVerifier: string;
}): Promise<SsoTokenResponse> {
  const response = await fetch(`${baseUrl}/public/sso/token`, {
    method: "POST",
    headers: {
      "Content-Type": "application/x-www-form-urlencoded",
      "X-Client-Platform": "android",
    },
    body: new URLSearchParams({
      grant_type: "authorization_code",
      code: input.code,
      redirect_uri: input.redirectUri,
      client_id: input.clientId,
      code_verifier: input.codeVerifier,
    }).toString(),
  });
  const body = (await response.json().catch(() => null)) as
    | { data?: SsoTokenResponse; error?: { code: string; message: string } }
    | null;
  if (!response.ok || !body?.data) {
    throw new ApiError(
      response.status,
      body?.error?.code ?? "SSO_TOKEN_ERROR",
      body?.error?.message ?? "Gagal menukar kode SSO.",
    );
  }
  return body.data;
}
