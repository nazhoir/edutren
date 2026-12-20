import {
	type ContextMembership,
	EdutrenApiError,
	EdutrenClient,
	type MeResponse,
	type ModuleUi,
} from "@edutren/api-client";
import {
	getTerminology,
	type TerminologyDictionary,
} from "@edutren/i18n-terms";
import { signalApiError } from "../app/moduleSignals";
import {
	type FeatureAction,
	type FeatureGrant,
	featureAllows,
} from "../shared/core/permissions";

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
	// Override akses fitur per layar (`module/table`) untuk peran aktif.
	featureGrants = $state<FeatureGrant[]>([]);
	isSuperadmin = $state(false);
	// Menu web modul aktif dari manifest server (`/apps/ui`). Dipakai untuk modul
	// yang tidak punya konfigurasi layar lokal (paket `.pmod`); kosong = belum dimuat.
	moduleUi = $state<ModuleUi[]>([]);
	// Istilah dari `/auth/me`: preset per jenis lembaga sudah ditimpa `terminology_overrides`
	// lembaga di server, jadi UI tidak perlu menyusun ulang.
	terminology = $state<Partial<TerminologyDictionary> | null>(null);
	isLoading = $state(false);
	// true setelah percobaan pemulihan sesi pertama selesai (berhasil atau tidak).
	hydrated = $state(false);
	// Halaman tamu (masuk/aktivasi/setup) sedang menjalankan alurnya sendiri — mis.
	// pemilih ruang kerja setelah login. Guard klien tidak mengalihkan selama aktif.
	authFlow = $state(false);

	readonly client: EdutrenClient;

	readonly terms = $derived(
		getTerminology(
			this.activeContext?.institution_category,
			this.terminology ?? undefined,
		),
	);

	constructor() {
		// Default relatif: browser memanggil /api/v1 di origin yang sama (diproksikan server).
		const apiBase = (import.meta.env?.PUBLIC_API_BASE_URL || "/api/v1").replace(
			/\/$/,
			"",
		);

		this.client = new EdutrenClient({
			baseUrl: apiBase,
			platform: "web",
			refresh: () => this.renew(),
			onError: (error) => signalApiError(error.body.code),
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

	private applyMe(me: MeResponse) {
		this.userId = me.user_id;
		this.userName = me.full_name;
		this.userEmail = me.email ?? null;
		this.userPhone = me.phone ?? null;
		this.activeContext = me.active_context ?? null;
		this.availableContexts = me.available_contexts;
		this.enabledModules = me.enabled_modules;
		this.permissions = me.permissions ?? [];
		this.featureGrants = me.feature_grants ?? [];
		this.terminology =
			(me.terminology as Partial<TerminologyDictionary> | undefined) ?? null;
		this.isSuperadmin = me.is_superadmin;
		this.authenticated = true;
		void this.loadModuleUi(me);
	}

	private moduleUiKey = "";

	// Dimuat ulang hanya bila daftar modul/konteks berubah; gagal = tetap pakai
	// registri lokal (menu modul bawaan tidak bergantung pada endpoint ini).
	private async loadModuleUi(me: MeResponse) {
		const key = `${me.active_context?.id ?? ""}|${[...me.enabled_modules].sort().join(",")}`;
		if (key === this.moduleUiKey) return;
		this.moduleUiKey = key;
		if (!me.active_context || me.enabled_modules.length === 0) {
			this.moduleUi = [];
			return;
		}
		try {
			this.moduleUi = await this.client.listModuleUi();
		} catch {
			this.moduleUiKey = "";
		}
	}

	private lastSync = 0;

	async hydrate() {
		this.isLoading = true;
		try {
			this.applyMe(await this.client.me());
			this.lastSync = Date.now();
		} catch {
			this.logout();
		} finally {
			this.isLoading = false;
			this.hydrated = true;
		}
	}

	private refreshing: Promise<void> | null = null;

	/**
	 * Segarkan modul aktif, izin, dan konteks dari `/auth/me` tanpa status memuat
	 * (dipakai saat jendela kembali fokus atau server menjawab `MODULE_NOT_ENABLED`).
	 * Paling sering sekali per `minIntervalMs`. Berbeda dengan `hydrate`, galat
	 * jaringan tidak mengeluarkan pengguna; hanya 401 (sesi benar-benar habis).
	 */
	refresh(minIntervalMs = 60_000): Promise<void> {
		if (!this.authenticated || this.isLoading) return Promise.resolve();
		if (Date.now() - this.lastSync < minIntervalMs) return Promise.resolve();
		this.refreshing ??= (async () => {
			try {
				this.applyMe(await this.client.me());
			} catch (err) {
				if (err instanceof EdutrenApiError && err.status === 401) this.logout();
			} finally {
				this.lastSync = Date.now();
				this.refreshing = null;
			}
		})();
		return this.refreshing;
	}

	// Sesi masih bisa dipulihkan selama cookie belum terbukti tidak ada. Sebelum
	// hidrasi selesai dipakai `hint` (cookie ada/tidak, dari server lewat
	// `page.data.sessionHint`); tanpa petunjuk bersikap optimistis agar halaman
	// terproteksi tidak terlempar ke /login saat cookie masih sah.
	hasSession(hint = true): boolean {
		return this.hydrated ? this.authenticated : hint;
	}

	/**
	 * Apakah peran aktif punya akses `action` pada layar `module/table`?
	 * `undefined` = belum ada override, jadi izin peran yang menentukan.
	 */
	featureAccess(
		module: string | undefined,
		table: string | undefined,
		action: FeatureAction,
	): boolean | undefined {
		if (this.isSuperadmin) return true;
		return featureAllows(this.featureGrants, module, table, action);
	}

	async switchContext(membershipId: string) {
		// Proksi menerbitkan cookie baru dari respons switch-context.
		await this.client.switchContext(membershipId);
		await this.hydrate();
	}

	logout(): Promise<void> {
		// Cabut refresh token di server dan hapus cookie lewat proksi. Hanya bila
		// memang ada sesi; mencegah panggilan berulang saat sesi sudah mati.
		// Tunggu promise ini sebelum pindah ke `/login`: guard server mengalihkan
		// pengguna yang cookie-nya masih sah.
		const hadSession = this.authenticated;
		this.authenticated = false;
		this.userId = null;
		this.userName = null;
		this.userEmail = null;
		this.userPhone = null;
		this.activeContext = null;
		this.availableContexts = [];
		this.enabledModules = [];
		this.moduleUi = [];
		this.moduleUiKey = "";
		this.permissions = [];
		this.featureGrants = [];
		this.terminology = null;
		this.isSuperadmin = false;
		if (!hadSession) return Promise.resolve();
		return this.client.logout().then(
			() => undefined,
			() => undefined,
		);
	}
}

export const session = new SessionStore();
