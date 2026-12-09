import * as SecureStore from "expo-secure-store";

const baseUrl = (process.env.EXPO_PUBLIC_API_BASE_URL ?? "http://localhost:8080/api/v1").replace(
  /\/$/,
  "",
);

const TOKEN_KEY = "postren_access_token";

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

export async function setToken(token: string | null): Promise<void> {
  if (token) await SecureStore.setItemAsync(TOKEN_KEY, token);
  else await SecureStore.deleteItemAsync(TOKEN_KEY);
}

export async function request<T>(path: string, init: RequestInit = {}): Promise<T> {
  const token = await getToken();
  const headers = new Headers(init.headers);
  headers.set("Content-Type", "application/json");
  headers.set("X-Client-Platform", "android");
  if (token) headers.set("Authorization", `Bearer ${token}`);

  const response = await fetch(`${baseUrl}${path}`, { ...init, headers });
  const body = (await response.json().catch(() => null)) as
    | { data?: T; error?: { code: string; message: string } }
    | null;
  if (!response.ok) {
    const error = body?.error;
    throw new ApiError(response.status, error?.code ?? "HTTP_ERROR", error?.message ?? "Permintaan gagal.");
  }
  return body?.data as T;
}

export function post<T>(path: string, payload: unknown): Promise<T> {
  return request<T>(path, { method: "POST", body: JSON.stringify(payload) });
}

export function list<T>(path: string): Promise<T[]> {
  return request<T[]>(path);
}
