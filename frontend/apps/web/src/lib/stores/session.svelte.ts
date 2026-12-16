import {
	type ContextMembership,
	EdutrenClient,
} from "@edutren/api-client";
import { getTerminology, type TerminologyDictionary } from "@edutren/i18n-terms";

// Token disimpan di cookie HttpOnly oleh proksi SvelteKit; JavaScript tidak
// pernah membaca atau menulisnya. Semua panggilan API cukup mengandalkan cookie.
class SessionStore {
	authenticated = $state(false);
	userId = $state<string | null>(null);
	userName = $state<string | null>(null);
	userEmail = $state<string | null>(null);
	userPhone = $state<string | null>(null);
	activeContext = $state<ContextMembership | null>(null);
	availableContexts = $state<ContextMembership[]>([]);
	enabledModules = $state<string[]>([]);
	// Izin efektif peran aktif dari `/auth/me`; kosong berarti belum dimuat (UI optimistis).
	permissions = $state<string[]>([]);
	isSuperadmin = $state(false);
	// Istilah dari `/auth/me`: preset per jenis lembaga sudah ditimpa `terminology_overrides`
	// lembaga di server (T-263), jadi UI tidak perlu menyusun ulang.
	terminology = $state<Partial<TerminologyDictionary> | null>(null);
	isLoading = $state(false);
	// true setelah percobaan pemulihan sesi pertama selesai (berhasil atau tidak).
	hydrated = $state(false);

	readonly client: EdutrenClient;

	readonly terms = $derived(
		getTerminology(
			this.activeContext?.institution_category,
			this.terminology ?? undefined,
		),
	);

	constructor() {
		// Default relatif: browser memanggil /api/v1 di origin yang sama (diproksikan server).
		const apiBase = (
			import.meta.env?.PUBLIC_API_BASE_URL || "/api/v1"
		).replace(/\/$/, "");

		this.client = new EdutrenClient({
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
			this.userId = me.user_id;
			this.userName = me.full_name;
			this.userEmail = me.email ?? null;
			this.userPhone = me.phone ?? null;
			this.activeContext = me.active_context ?? null;
			this.availableContexts = me.available_contexts;
			this.enabledModules = me.enabled_modules;
			this.permissions = me.permissions ?? [];
			this.terminology = (me.terminology as Partial<TerminologyDictionary> | undefined) ?? null;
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
		this.userId = null;
		this.userName = null;
		this.userEmail = null;
		this.userPhone = null;
		this.activeContext = null;
		this.availableContexts = [];
		this.enabledModules = [];
		this.terminology = null;
		this.isSuperadmin = false;
		if (hadSession) {
			void this.client.logout().catch(() => undefined);
		}
	}
}

export const session = new SessionStore();
