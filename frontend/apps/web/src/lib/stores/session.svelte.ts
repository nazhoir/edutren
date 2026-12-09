import {
	type ContextMembership,
	PostrenClient,
} from "@postren/api-client";
import { getTerminology } from "@postren/i18n-terms";

// Token disimpan di cookie HttpOnly oleh proksi SvelteKit; JavaScript tidak
// pernah membaca atau menulisnya. Semua panggilan API cukup mengandalkan cookie.
class SessionStore {
	authenticated = $state(false);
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
			refresh: () => this.renew(),
		});
	}

	// Tukar refresh token (30 hari, dari cookie) dengan access token baru (15 menit).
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
		try {
			const res = await this.client.refreshToken("");
			this.activeContext = res.active_context ?? null;
			this.availableContexts = res.available_contexts;
			this.authenticated = true;
			return true;
		} catch {
			this.logout();
			return false;
		}
	}

	async hydrate() {
		this.isLoading = true;
		try {
			const me = await this.client.me();
			this.userName = me.full_name;
			this.activeContext = me.active_context ?? null;
			this.availableContexts = me.available_contexts;
			this.enabledModules = me.enabled_modules;
			this.isSuperadmin = me.is_superadmin;
			this.authenticated = true;
		} catch {
			this.logout();
		} finally {
			this.isLoading = false;
			this.hydrated = true;
		}
	}

	// Sesi masih bisa dipulihkan selama cookie belum terbukti tidak ada. Sebelum
	// hidrasi selesai, bersikap optimistis agar halaman terproteksi tidak
	// terlempar ke /login saat cookie masih sah.
	hasSession(): boolean {
		return this.hydrated ? this.authenticated : true;
	}

	async switchContext(membershipId: string) {
		// Proksi menerbitkan cookie baru dari respons switch-context.
		await this.client.switchContext(membershipId);
		await this.hydrate();
	}

	logout() {
		// Cabut refresh token di server dan hapus cookie lewat proksi. Hanya bila
		// memang ada sesi; mencegah panggilan berulang saat sesi sudah mati.
		const hadSession = this.authenticated;
		this.authenticated = false;
		this.userName = null;
		this.activeContext = null;
		this.availableContexts = [];
		this.enabledModules = [];
		this.isSuperadmin = false;
		if (hadSession) {
			void this.client.logout().catch(() => undefined);
		}
	}
}

export const session = new SessionStore();
