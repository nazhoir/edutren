import {
	type ContextMembership,
	PostrenClient,
} from "@postren/api-client";
import { getTerminology } from "@postren/i18n-terms";

const TOKEN_KEY = "postren_access_token";
const REFRESH_KEY = "postren_refresh_token";
const ACCESS_MAX_AGE = 15 * 60;
const REFRESH_MAX_AGE = 30 * 24 * 60 * 60;

function readCookie(key: string): string | null {
	if (typeof document === "undefined") {
		return null;
	}
	const prefix = `${key}=`;
	for (const part of document.cookie.split(";")) {
		const entry = part.trim();
		if (entry.startsWith(prefix)) {
			return decodeURIComponent(entry.slice(prefix.length));
		}
	}
	return null;
}

function writeCookie(
	key: string,
	value: string,
	maxAgeSecs: number,
	domain: string | null,
) {
	if (typeof document === "undefined") {
		return;
	}
	const secure = window.location.protocol === "https:" ? "; Secure" : "";
	const scope = domain ? `; Domain=${domain}` : "";
	document.cookie = `${key}=${encodeURIComponent(value)}; Path=/; SameSite=Lax; Max-Age=${maxAgeSecs}${scope}${secure}`;
}

// Token dulu disimpan di localStorage; dibaca sebagai fallback agar sesi lama tidak hilang.
function readStoredToken(key: string): string | null {
	if (typeof window === "undefined") {
		return null;
	}
	return readCookie(key) ?? window.localStorage.getItem(key);
}

class SessionStore {
	accessToken = $state<string | null>(readStoredToken(TOKEN_KEY));
	refreshToken = $state<string | null>(readStoredToken(REFRESH_KEY));
	// `.domain-dasar` saat modul dibuka dari subdomain; null = cookie host-only.
	cookieDomain = $state<string | null>(null);
	private resolvedHost: string | null = null;
	private cookieDomainPending: Promise<void> | null = null;
	userName = $state<string | null>(null);
	activeContext = $state<ContextMembership | null>(null);
	availableContexts = $state<ContextMembership[]>([]);
	enabledModules = $state<string[]>([]);
	isSuperadmin = $state(false);
	isLoading = $state(false);
	// true setelah percobaan pemulihan sesi pertama selesai (berhasil atau tidak).
	hydrated = $state(false);

	readonly client: PostrenClient;

	readonly terms = $derived(
		getTerminology(this.activeContext?.institution_category),
	);

	constructor() {
		// Default relatif: browser memanggil /api/v1 di origin yang sama (diproksikan server).
		const apiBase = (
			import.meta.env?.PUBLIC_API_BASE_URL || "/api/v1"
		).replace(/\/$/, "");

		this.client = new PostrenClient({
			baseUrl: apiBase,
			platform: "web",
			getToken: () => this.accessToken,
			refresh: () => this.renew(),
		});
	}

	// Saat cookie dipasang untuk domain induk, cookie host-only lama harus dibuang
	// agar tidak ada dua token dengan nama sama.
	private writeTokenCookie(key: string, value: string, maxAgeSecs: number) {
		if (this.cookieDomain) {
			writeCookie(key, "", 0, null);
		}
		writeCookie(key, value, maxAgeSecs, this.cookieDomain);
	}

	private persistTokens() {
		if (typeof window === "undefined") {
			return;
		}
		if (this.accessToken) {
			this.writeTokenCookie(TOKEN_KEY, this.accessToken, ACCESS_MAX_AGE);
		} else {
			writeCookie(TOKEN_KEY, "", 0, null);
			writeCookie(TOKEN_KEY, "", 0, this.cookieDomain);
		}
		if (this.refreshToken) {
			this.writeTokenCookie(REFRESH_KEY, this.refreshToken, REFRESH_MAX_AGE);
		} else {
			writeCookie(REFRESH_KEY, "", 0, null);
			writeCookie(REFRESH_KEY, "", 0, this.cookieDomain);
		}
		window.localStorage.removeItem(TOKEN_KEY);
		window.localStorage.removeItem(REFRESH_KEY);
	}

	// Cari domain cookie bersama dari server; dipanggil sekali per host.
	async resolveCookieDomain() {
		if (typeof window === "undefined") {
			return;
		}
		const host = window.location.hostname;
		if (this.resolvedHost === host) {
			return;
		}
		this.cookieDomainPending ??= (async () => {
			try {
				const res = await this.client.getPublicDomainCookie(host);
				this.cookieDomain = res.cookie_domain ?? null;
			} catch {
				this.cookieDomain = null;
			}
			this.resolvedHost = host;
		})();
		await this.cookieDomainPending;
		this.persistTokens();
	}

	setTokens(accessToken: string, refreshToken: string) {
		this.accessToken = accessToken;
		// switch-context tidak menerbitkan refresh token baru; jangan hapus yang lama.
		if (refreshToken) {
			this.refreshToken = refreshToken;
		}
		this.persistTokens();
	}

	// Tukar refresh token (30 hari) dengan access token baru (15 menit).
	// Satu permintaan saja agar rotasi token tidak saling membatalkan saat beberapa
	// request kena 401 bersamaan.
	private renewing: Promise<boolean> | null = null;

	private renew(): Promise<boolean> {
		this.renewing ??= this.doRenew().finally(() => {
			this.renewing = null;
		});
		return this.renewing;
	}

	private async doRenew(): Promise<boolean> {
		const stored = this.refreshToken;
		if (!stored) {
			return false;
		}
		try {
			const res = await this.client.refreshToken(stored);
			this.setTokens(res.access_token, res.refresh_token);
			this.activeContext = res.active_context ?? null;
			this.availableContexts = res.available_contexts;
			return true;
		} catch {
			this.logout();
			return false;
		}
	}

	async hydrate() {
		await this.resolveCookieDomain();
		if (!this.accessToken && this.refreshToken) {
			// Access token hilang tapi sesi masih bisa dipulihkan dari refresh token.
			await this.renew();
		}
		if (!this.accessToken) {
			this.hydrated = true;
			return;
		}
		this.isLoading = true;
		try {
			const me = await this.client.me();
			this.userName = me.full_name;
			this.activeContext = me.active_context ?? null;
			this.availableContexts = me.available_contexts;
			this.enabledModules = me.enabled_modules;
			this.isSuperadmin = me.is_superadmin;
		} catch {
			this.logout();
		} finally {
			this.isLoading = false;
			this.hydrated = true;
		}
	}

	// Sesi masih bisa dipulihkan bila salah satu token tersimpan.
	hasSession(): boolean {
		return Boolean(this.accessToken || this.refreshToken);
	}

	async switchContext(membershipId: string) {
		const res = await this.client.switchContext(membershipId);
		this.setTokens(res.access_token, res.refresh_token);
		this.activeContext = res.active_context ?? null;
		this.availableContexts = res.available_contexts;
		await this.hydrate();
	}

	logout() {
		this.accessToken = null;
		this.refreshToken = null;
		if (typeof window !== "undefined") {
			window.localStorage.removeItem(TOKEN_KEY);
			window.localStorage.removeItem(REFRESH_KEY);
		}
		this.persistTokens();
		this.userName = null;
		this.activeContext = null;
		this.availableContexts = [];
		this.enabledModules = [];
		this.isSuperadmin = false;
	}
}

export const session = new SessionStore();
