import {
	type ContextMembership,
	EdutrenApiError,
	EdutrenClient,
	type Impersonation,
	type MeResponse,
	type ModuleUi,
} from "@edutren/api-client";
import {
	getTerminology,
	type TerminologyDictionary,
} from "@edutren/i18n-terms";
import { signalApiError } from "../app/shell/moduleSignals";
import { timetableReadOnly } from "../shared/core/timetableRoles";
import {
	mayWrite,
	mayWriteTable,
	moduleAccess,
} from "../shared/core/foundationPolicy";
import {
	type FeatureAction,
	type FeatureGrant,
	featureAllows,
} from "../shared/core/permissions";

/** Where the administrator was when they opened someone's account. */
const VISIT_FROM = "edutren_visit_from";

// Tokens are stored in an HttpOnly cookie by the SvelteKit proxy; JavaScript never
// reads or writes them. All API calls just rely on the cookie.
class SessionStore {
	authenticated = $state(false);
	userId = $state<string | null>(null);
	userName = $state<string | null>(null);
	userEmail = $state<string | null>(null);
	userPhone = $state<string | null>(null);
	activeContext = $state<ContextMembership | null>(null);
	availableContexts = $state<ContextMembership[]>([]);
	enabledModules = $state<string[]>([]);
	// Effective permissions of the active role from `/auth/me`; empty means not loaded yet (optimistic UI).
	permissions = $state<string[]>([]);
	// Per-screen feature access overrides (`module/table`) for the active role.
	featureGrants = $state<FeatureGrant[]>([]);
	isSuperadmin = $state(false);
	/** Minutes without activity before signing out; null = never. */
	idleLimitMinutes = $state<number | null>(null);
	/** The session ended by itself, so the sign-in page can say so. */
	ended = $state(false);
	/** An administrator works in this account; null in one's own. */
	impersonation = $state<Impersonation | null>(null);
	// Web menus of active modules from the server manifest (`/apps/ui`). Used for modules
	// that have no local screen configuration (`.pmod` packages); empty = not loaded yet.
	moduleUi = $state<ModuleUi[]>([]);
	// Terms from `/auth/me`: the per-institution-type preset is already overridden by the institution's
	// `terminology_overrides` on the server, so the UI does not need to rebuild it.
	terminology = $state<Partial<TerminologyDictionary> | null>(null);
	isLoading = $state(false);
	// true after the first session restore attempt finishes (successful or not).
	hydrated = $state(false);
	// A guest page (sign in/activation/setup) is running its own flow — e.g. the
	// workspace picker after login. The client guard does not redirect while it is active.
	authFlow = $state(false);

	readonly client: EdutrenClient;

	readonly terms = $derived(
		getTerminology(
			this.activeContext?.institution_category,
			this.terminology ?? undefined,
		),
	);

	/** The active context with its permissions: what decides the work area (`routes.ts`). */
	readonly workContext = $derived(
		this.activeContext && {
			...this.activeContext,
			permissions: this.permissions,
		},
	);

	/** The account changed for every tab, because they share one cookie. */
	private readonly accountChanged =
		typeof BroadcastChannel === "undefined"
			? null
			: new BroadcastChannel("edutren_account");
	/** The page is being replaced; what still fails on it must not sign anyone out. */
	private leaving = false;

	constructor() {
		if (this.accountChanged) {
			this.accountChanged.onmessage = () => this.leaveTo("/", false);
		}
		// Relative default: the browser calls /api/v1 on the same origin (proxied by the server).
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

	// Exchange the refresh token (30 days, from the cookie) for a new access token (15 minutes).
	// Only one request so token rotations do not cancel each other when several
	// requests hit 401 at the same time.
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
		} catch (err) {
			if (
				err instanceof EdutrenApiError &&
				err.body.code === "IMPERSONATION_ENDED"
			) {
				this.leaveTo(this.visitedFrom());
				return false;
			}
			this.ended = this.authenticated;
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
		this.idleLimitMinutes = me.idle_limit_minutes ?? null;
		this.impersonation = me.impersonation ?? null;
		this.ended = false;
		this.authenticated = true;
		void this.loadModuleUi(me);
	}

	private moduleUiKey = "";

	// Only reloaded when the module/context list changes; on failure keep using the
	// local registry (built-in module menus do not depend on this endpoint).
	private async loadModuleUi(me: MeResponse) {
		const key = `${me.active_context?.id ?? ""}|${[...me.enabled_modules].sort().join(",")}`;
		if (key === this.moduleUiKey) return;
		this.moduleUiKey = key;
		if (!me.active_context || me.enabled_modules.length === 0) {
			this.moduleUi = [];
			return;
		}
		try {
			const result = await this.client.listModuleUi();
			if (this.moduleUiKey !== key) return;
			this.moduleUi = result;
		} catch {
			if (this.moduleUiKey === key) this.moduleUiKey = "";
		}
	}

	private lastSync = 0;
	private hydrateToken = 0;

	async hydrate() {
		const token = ++this.hydrateToken;
		this.isLoading = true;
		try {
			const me = await this.client.me();
			if (token !== this.hydrateToken) return;
			this.applyMe(me);
			this.lastSync = Date.now();
		} catch {
			if (token !== this.hydrateToken) return;
			await this.logout();
		} finally {
			if (token === this.hydrateToken) {
				this.isLoading = false;
				this.hydrated = true;
			}
		}
	}

	private refreshing: Promise<void> | null = null;

	/**
	 * Refresh the active modules, permissions, and context from `/auth/me` without a loading state
	 * (used when the window regains focus or the server answers `MODULE_NOT_ENABLED`).
	 * At most once per `minIntervalMs`. Unlike `hydrate`, network errors
	 * do not sign the user out; only a 401 does (the session really ended).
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

	// The session can still be restored as long as the cookie is not proven absent. Before
	// hydration finishes, `hint` is used (cookie present or not, from the server through
	// `page.data.sessionHint`); without a hint, be optimistic so protected pages
	// are not thrown to /login while the cookie is still valid.
	hasSession(hint = true): boolean {
		return this.hydrated ? this.authenticated : hint;
	}

	/**
	 * Does the active role have `action` access on the `module/table` screen?
	 * `undefined` = no override yet, so the role permission decides.
	 */
	featureAccess(
		module: string | undefined,
		table: string | undefined,
		action: FeatureAction,
	): boolean | undefined {
		// Applies to the instance owner too while the Foundation role is active.
		const access = moduleAccess(this.activeContext, module);
		if (
			access === "closed" ||
			(action !== "view" && !mayWriteTable(this.activeContext, module, table))
		) {
			return false;
		}
		if (this.isSuperadmin) return true;
		if (
			action !== "view" &&
			timetableReadOnly(this.activeContext?.role_code, table)
		)
			return false;
		return featureAllows(this.featureGrants, module, table, action);
	}

	get roleCode(): string | undefined {
		return this.activeContext?.role_code;
	}

	/** The active role may only view (and decide) in this module. */
	viewOnly(module: string | undefined): boolean {
		return moduleAccess(this.activeContext, module) === "view";
	}

	/** May the active role add, edit, or delete rows of this table? */
	mayWriteTable(
		module: string | undefined,
		table: string | undefined,
	): boolean {
		return mayWriteTable(this.activeContext, module, table);
	}

	/** May the active role call this write route? Permissions are checked separately. */
	mayWrite(module: string | undefined, method: string, path: string): boolean {
		return mayWrite(this.activeContext, module, method, path);
	}

	async switchContext(membershipId: string) {
		// The proxy issues new cookies from the switch-context response.
		await this.client.switchContext(membershipId);
		const { invalidateRelationLabels } = await import(
			"../app/data/relationLabels.svelte"
		);
		invalidateRelationLabels();
		await this.hydrate();
	}

	/** A full page load: nothing of the previous account may stay on the screen. */
	private leaveTo(href: string, tell = true) {
		if (this.leaving) return;
		this.leaving = true;
		if (tell) this.accountChanged?.postMessage("changed");
		location.assign(href);
	}

	private visitedFrom(): string {
		const from = sessionStorage.getItem(VISIT_FROM);
		sessionStorage.removeItem(VISIT_FROM);
		return from?.startsWith("/") && !from.startsWith("//") ? from : "/users";
	}

	/** Work in someone else's account until `stopImpersonation`, an hour at most. */
	async impersonate(membershipId: string, reason: string) {
		await this.client.startImpersonation(membershipId, reason);
		sessionStorage.setItem(VISIT_FROM, location.pathname + location.search);
		this.leaveTo("/");
	}

	async stopImpersonation() {
		// The proxy drops the cookie whatever the server answers.
		await this.client.stopImpersonation().catch(() => undefined);
		this.leaveTo(this.visitedFrom());
	}

	/** Nobody was at the screen: an administrator in someone's account is signed out as well. */
	async endIdle() {
		if (this.impersonation) {
			await this.client.stopImpersonation().catch(() => undefined);
			this.impersonation = null;
		}
		this.ended = true;
		await this.logout();
	}

	logout(): Promise<void> {
		if (this.leaving) return new Promise(() => {});
		// Signing out of a visit leads back to one's own account; the page is replaced, so whoever
		// waits for this to open `/login` never gets there.
		if (this.impersonation) {
			void this.stopImpersonation();
			return new Promise(() => {});
		}
		// Revoke the refresh token on the server and delete the cookie through the proxy. Only when
		// there really is a session; prevents repeated calls when the session is already dead.
		// Wait for this promise before moving to `/login`: the server guard redirects
		// users whose cookie is still valid.
		void import("../app/data/relationLabels.svelte").then((m) =>
			m.invalidateRelationLabels(),
		);
		this.hydrateToken += 1;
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
		// A running `hydrate` was just made stale, so its answer is given here: without it, a page
		// opened with a revoked session would wait forever instead of moving to `/login`.
		this.isLoading = false;
		this.hydrated = true;
		if (!hadSession) return Promise.resolve();
		return this.client.logout().then(
			() => undefined,
			() => undefined,
		);
	}
}

export const session = new SessionStore();
