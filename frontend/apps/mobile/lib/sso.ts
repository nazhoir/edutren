import * as Crypto from "expo-crypto";
import * as WebBrowser from "expo-web-browser";
import { ApiError, exchangeSsoCode, setToken } from "./api";

// Alur SSO mobile (T-243): browser sistem, bukan WebView. Halaman
// `<web>/sso/authorize` memakai cookie sesi web lalu mengalihkan ke skema
// aplikasi; kode ditukar dengan PKCE S256 sehingga tidak ada token di URL.
const webOrigin = (process.env.EXPO_PUBLIC_WEB_URL ?? "http://localhost:5173").replace(/\/$/, "");
const clientId = process.env.EXPO_PUBLIC_SSO_CLIENT_ID ?? "";
const redirectUri = process.env.EXPO_PUBLIC_SSO_REDIRECT_URI ?? "postren://auth/callback";

export function ssoConfigured(): boolean {
  return clientId.trim().length > 0;
}

// Verifier heksadesimal 64 karakter: termasuk karakter unreserved RFC 7636
// (43–128) dan berasal dari RNG aman `Crypto.randomUUID`.
function createVerifier(): string {
  return (Crypto.randomUUID() + Crypto.randomUUID()).replace(/-/g, "");
}

function base64Url(value: string): string {
  return value.replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

export async function loginWithSso(): Promise<void> {
  if (!ssoConfigured()) {
    throw new ApiError(0, "SSO_NOT_CONFIGURED", "SSO mobile belum dikonfigurasi pada build ini.");
  }
  const verifier = createVerifier();
  const challenge = base64Url(
    await Crypto.digestStringAsync(Crypto.CryptoDigestAlgorithm.SHA256, verifier, {
      encoding: Crypto.CryptoEncoding.BASE64,
    }),
  );
  const state = Crypto.randomUUID();
  const params = new URLSearchParams({
    client_id: clientId,
    redirect_uri: redirectUri,
    response_type: "code",
    code_challenge: challenge,
    code_challenge_method: "S256",
    scope: "openid profile",
    state,
  });
  const result = await WebBrowser.openAuthSessionAsync(
    `${webOrigin}/sso/authorize?${params.toString()}`,
    redirectUri,
  );
  if (result.type !== "success") {
    throw new ApiError(0, "SSO_CANCELLED", "Login dibatalkan.");
  }
  // RN tidak selalu bisa mem-parse URL berskema kustom; ambil query apa adanya.
  const query = result.url.includes("?") ? result.url.slice(result.url.indexOf("?") + 1) : "";
  const returned = new URLSearchParams(query);
  if (returned.get("state") !== state) {
    throw new ApiError(400, "SSO_STATE_MISMATCH", "State SSO tidak cocok; ulangi login.");
  }
  const code = returned.get("code");
  if (!code) {
    throw new ApiError(400, "SSO_CODE_MISSING", "Kode otorisasi tidak diterima.");
  }
  const tokens = await exchangeSsoCode({
    code,
    redirectUri,
    clientId,
    codeVerifier: verifier,
  });
  await setToken(tokens.access_token, tokens.refresh_token);
}
