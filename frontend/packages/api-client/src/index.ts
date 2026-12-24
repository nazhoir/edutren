export interface ApiFieldError {
	field: string;
	issue: string;
}

export interface ApiErrorBody {
	code: string;
	rule_ref?: string;
	message: string;
	field_errors?: ApiFieldError[];
	trace_id: string;
}

export class EdutrenApiError extends Error {
	readonly status: number;
	readonly body: ApiErrorBody;

	constructor(status: number, body: ApiErrorBody) {
		super(body.message);
		this.name = "EdutrenApiError";
		this.status = status;
		this.body = body;
	}
}

export interface ContextMembership {
	id: string;
	scope_type: "FOUNDATION" | "INSTITUTION" | "GUARDIAN" | "STUDENT";
	foundation_id?: string | null;
	institution_id?: string | null;
	workspace_name: string;
	institution_category?: string | null;
	governance_mode?: string | null;
	role_code: string;
}

export interface AuthTokenResponse {
	access_token: string;
	refresh_token: string;
	expires_in_secs: number;
	active_context?: ContextMembership | null;
	available_contexts: ContextMembership[];
	/** The MFA step is not done yet; exchange it through `/auth/mfa/verify`. */
	mfa_challenge?: string | null;
	/** The user's role requires MFA but it has not been enrolled yet. */
	mfa_enrollment_required?: boolean | null;
}

export interface MeResponse {
	user_id: string;
	full_name: string;
	email?: string | null;
	phone?: string | null;
	active_context?: ContextMembership | null;
	available_contexts: ContextMembership[];
	enabled_modules: string[];
	is_superadmin: boolean;
	terminology?: Record<string, unknown>;
	/** Effective permissions of the active role (`MANAGE`, `APPROVE`, `FINANCE_WRITE`, …). */
	permissions?: string[];
	/** Per-screen feature access overrides (`module/table`) for the active role. */
	feature_grants?: FeatureGrant[];
}

export interface FeatureGrant {
	feature_key: string;
	can_view: boolean;
	can_create: boolean;
	can_edit: boolean;
	can_delete: boolean;
}

export interface SetupStatus {
	needs_setup: boolean;
}

/** One server readiness checklist item (`GET /system/readiness`). */
export interface ReadinessCheck {
	key: string;
	label: string;
	ok: boolean;
	/** Required for production; otherwise recommended. */
	required: boolean;
	hint: string;
}

/** Private file metadata (F1.06); its content only through a temporary download link. */
export interface PrivateFileDto {
	id: string;
	purpose: string;
	file_name: string;
	mime_type: string;
	size_bytes: number;
	sha256: string;
	created_at: string;
}

/** Password and login lockout policy (F1.07), one row per installation. */
export interface SecuritySettingsInput {
	password_min_length: number;
	login_max_failures_account: number;
	login_max_failures_ip: number;
	lockout_minutes: number;
	/** F1.06: audit log retention (365–3650 days). */
	audit_retention_days?: number;
	/** F1.06: waiting period before data of deleted people is anonymized (7–3650 days). */
	deleted_person_retention_days?: number;
}

export type SecuritySettingsDto = SecuritySettingsInput;

export interface ReadinessDto {
	production: boolean;
	ready: boolean;
	checks: ReadinessCheck[];
}

export interface ActivationToken {
	user_id: string;
	membership_id: string;
	activation_token: string;
	expires_at: string;
}

export interface ManagedUser {
	user_id: string;
	membership_id: string;
	full_name: string;
	nik?: string | null;
	email?: string | null;
	role_code: string;
	is_active: boolean;
	has_pending_activation: boolean;
	/** A parent or student account. */
	is_portal?: boolean;
	/** Provider the account signs in with when it has no password here. */
	sso_provider?: "GOOGLE" | "MICROSOFT" | "EDUTREN" | null;
}

export interface RoleSpec {
	code: string;
	label: string;
	/** null = a core role that is always available. */
	module: string | null;
}

export interface LicenseChildInstitution {
	id: string;
	code?: string | null;
	name: string;
	level?: string | null;
	number_kind?: string | null;
	registration_number?: string | null;
	tax_id?: string | null;
	address?: string | null;
	regency?: string | null;
	province?: string | null;
	phone?: string | null;
	email?: string | null;
	site?: string | null;
	reviewed_admin?: boolean;
	/** Category and type this installation derives from the level. */
	category: "FORMAL" | "PESANTREN" | "DINIYAH" | "NON_FORMAL" | "HIGHER_ED";
	sub_type?: string | null;
	/** The institution already exists in this installation. */
	added: boolean;
}

export interface LicenseEntityInfo {
	id: string;
	kind: "foundation" | "institution" | string;
	code?: string | null;
	name: string;
	level?: string | null;
	number_kind?: string | null;
	registration_number?: string | null;
	tax_id?: string | null;
	address?: string | null;
	phone?: string | null;
	email?: string | null;
	site?: string | null;
	institutions: LicenseChildInstitution[];
	/** True when the inspected license runs in development mode. */
	development?: boolean;
}

export interface DevSeedSummary {
	modules_enabled: number;
	number_formats: number;
	persons: number;
	employees: number;
	students: number;
	academic_periods: number;
}

export interface WorkspaceOptions {
	can_create_foundation: boolean;
	can_create_standalone_institution: boolean;
	can_create_institution_under_foundation: boolean;
	foundation_exists: boolean;
	standalone_institutions: number;
	/** The server verifies the license token signature (`v4.public.…`). */
	license_signed?: boolean;
	/** Origin of the Edutren dashboard where license tokens are created. */
	license_console_url?: string | null;
	/** The unique code is enough to add an institution under the Foundation. */
	institution_by_code?: boolean;
}

/** Status of one workspace license token (`GET /license-status`, admin only). */
export interface LicenseStatusItem {
	org_name: string | null;
	org_type: string | null;
	/** `PENDING`, `VALID`, `EXPIRED`, `REVOKED`, or `UNVERIFIED`. */
	status: string;
	/** Development license from the Edutren dashboard. */
	development: boolean;
	checked_at: string | null;
	lock_after: string | null;
	locked: boolean;
	report_overdue: boolean;
	last_report_failed: boolean;
	latest_version: string | null;
	update_outdated: boolean;
	update_required: boolean;
	warning_code: string | null;
	warning_total: number | null;
	warning_quota: number | null;
}

export interface LicenseStatus {
	enforced: boolean;
	licenses: LicenseStatusItem[];
}

/** Web menu of one active module from the manifest (`GET /apps/ui`, audit 1797561512 Phase 3). */
export interface ModuleUiMenuItem {
	id: string;
	label: string;
	icon?: string | null;
	route: string;
	/** Manifest permission key `<module>.<action>`; empty = open to staff. */
	permission?: string | null;
}

export interface ModuleUiPage {
	id: string;
	type: "list" | "detail" | "form" | "dashboard" | "report" | "custom" | string;
	/** Module tables shown by the page. */
	entity?: string | null;
	route: string;
	permission?: string | null;
}

export interface ModuleUi {
	code: string;
	name: string;
	category: string;
	menu: ModuleUiMenuItem[];
	pages: ModuleUiPage[];
}

export interface FoundationModuleOverview {
	institutions: Array<{
		id: string;
		code: string;
		name: string;
		category: string;
	}>;
	modules: Array<{
		code: string;
		name: string;
		category: string;
		scope_only_institution: boolean;
		active_institution_ids: string[];
	}>;
}

export interface AppCatalogItem {
	code: string;
	/** `domain`, `platform`, or `connector`. */
	kind?: string;
	name: string;
	summary: string;
	category: string;
	/** `core` = master data, `plugin` = add-on. */
	tier: "core" | "plugin";
	depends_on: string[];
	is_enabled: boolean;
	/** `NOT_INSTALLED` (no row), `ACTIVE` (enabled), or `INACTIVE` (disabled, data kept). */
	state?: "NOT_INSTALLED" | "ACTIVE" | "INACTIVE";
	/** `required`, `recommended`, `optional`, or `hidden`. */
	fit?: string;
	/** Institution capability requirements not met yet. */
	unavailable_reason?: string | null;
	/** Included in the package recommended for this institution category. */
	in_bundle?: boolean;
}

/** Controlled institution type. */
export interface InstitutionTypeDto {
	code: string;
	category: string;
	label: string;
}

/** Module package suggestion for an institution category. */
export interface ModuleBundle {
	id: string;
	label: string;
	modules: string[];
}

/** One module lifecycle operation (recorded, previewable). */
export interface ModuleOperation {
	id: string;
	module_id: string | null;
	action: "INSTALL" | "DISABLE" | "INSTALL_GROUP" | "DISABLE_GROUP";
	status: "RUNNING" | "SUCCEEDED" | "FAILED";
	steps: Array<{ module: string; status: string }>;
	skipped: string[];
	error: string | null;
	actor_user_id: string | null;
	started_at: string;
	finished_at: string | null;
}

/** Module group (an install-together package or a runtime group under one menu). */
export interface ModuleGroup {
	code: string;
	label: string;
	kind: "BUNDLE" | "SUITE";
	category: string;
	members: Array<{ module_id: string; required: boolean }>;
	installed: boolean;
}

export interface ModuleOperationPreview {
	action: string;
	steps: string[];
	recommended: string[];
	unavailable_optional: string[];
	blocked: string[];
	provides_capabilities: string[];
	data_schemas: string[];
}

export interface GroupOperationResult {
	operation_id: string;
	group: string;
	installed_modules: string[];
	disabled_modules: string[];
	skipped: string[];
}

export interface ModuleDomainEntry {
	module_code: string;
	subdomain: string;
	hostname: string;
}

export interface GroupDomainEntry {
	group_code: string;
	subdomain: string;
	hostname: string;
}

export interface DomainSettings {
	configured: boolean;
	mode: "SINGLE" | "SUBDOMAIN";
	hostname: string;
	modules: ModuleDomainEntry[];
	groups: GroupDomainEntry[];
}

export interface DomainBinding {
	id: string;
	target_type: "WORKSPACE" | "GROUP" | "MODULE";
	target_code: string | null;
	hostname: string;
	path_prefix: string;
	kind: "PLATFORM_SUBDOMAIN" | "CUSTOM";
	is_primary: boolean;
	verification_status: "PENDING" | "VERIFIED" | "FAILED";
	verification_token: string | null;
	tls_status: "PENDING" | "ACTIVE" | "FAILED";
}

export interface InstallModuleResult {
	installed_modules: string[];
	restart_required: boolean;
	binary_errors?: string[];
}

export interface ModuleBinaryStatus {
	service: string;
	installed: boolean;
	running: boolean;
	port: number;
	remote: string | null;
}

export interface ModuleBinaryAction {
	service: string;
	installed: boolean;
	restart_required: boolean;
}

export interface ModulePlacement {
	service: string;
	/** Names of the modules served, not the binary name. */
	name: string;
	base_url: string | null;
}

export interface ModulePlacementSettings {
	placements: ModulePlacement[];
	restart_required: boolean;
}

export interface FoundationDto {
	id: string;
	code: string;
	name: string;
}

export interface InstitutionDto {
	id: string;
	foundation_id?: string | null;
	governance_mode: string;
	category: string;
	sub_type?: string | null;
	npsn?: string | null;
	nsm?: string | null;
	nspp?: string | null;
	nsmd?: string | null;
	diniyah_type?: string | null;
	parent_institution_id?: string | null;
	calendar?: string;
	code: string;
	name: string;
	timezone: string;
}

export interface ApiClientOptions {
	baseUrl: string;
	platform?: "web" | "android" | "ios";
	getToken?: () => string | null;
	// Refresh an expired access token. Returns true when a new token is available.
	refresh?: () => Promise<boolean>;
	/** Called for every error response before it is thrown (e.g. `MODULE_NOT_ENABLED`). */
	onError?: (error: EdutrenApiError) => void;
}

export interface ApiRequestOptions {
	/** `false` = do not try to refresh the token and retry on 401 (auth routes). */
	refresh?: boolean;
	/** `false` = the server sends a raw error body; the client wraps it into `EdutrenApiError`. */
	unwrap?: boolean;
	/** `true` = return the raw `Response` (e.g. a 302 redirect or a file download). */
	raw?: boolean;
}

/** The `request` options used by adapters & generic components: raw `{ error }` errors. */
export interface RawRequestOptions {
	/** `true` = do not skip the `{ error, code }` error body (generic adapter & `/rows` tables). */
	keepError?: boolean;
}

function randomUuid(): string {
	const c = globalThis.crypto;
	if (c && typeof c.randomUUID === "function") {
		return c.randomUUID();
	}
	if (c && typeof c.getRandomValues === "function") {
		const bytes = new Uint8Array(16);
		c.getRandomValues(bytes);
		bytes[6] = ((bytes[6] ?? 0) & 0x0f) | 0x40;
		bytes[8] = ((bytes[8] ?? 0) & 0x3f) | 0x80;
		const hex = Array.from(bytes, (b) => b.toString(16).padStart(2, "0"));
		return `${hex.slice(0, 4).join("")}-${hex.slice(4, 6).join("")}-${hex.slice(6, 8).join("")}-${hex.slice(8, 10).join("")}-${hex.slice(10, 16).join("")}`;
	}
	return "xxxxxxxx-xxxx-4xxx-yxxx-xxxxxxxxxxxx".replace(/[xy]/g, (ch) => {
		const r = (Math.random() * 16) | 0;
		return (ch === "x" ? r : (r & 0x3) | 0x8).toString(16);
	});
}

export class EdutrenClient {
	private readonly baseUrl: string;
	private readonly platform: "web" | "android" | "ios";
	private readonly getToken?: () => string | null;
	private readonly refresh?: () => Promise<boolean>;
	private readonly onError?: (error: EdutrenApiError) => void;

	constructor(options: ApiClientOptions) {
		this.baseUrl = options.baseUrl.replace(/\/$/, "");
		this.platform = options.platform ?? "web";
		this.getToken = options.getToken;
		this.refresh = options.refresh;
		this.onError = options.onError;
	}

	private async send(path: string, init: RequestInit): Promise<Response> {
		const headers = new Headers(init.headers);
		const isBinaryOrForm =
			init.body instanceof FormData ||
			init.body instanceof Blob ||
			init.body instanceof ArrayBuffer ||
			ArrayBuffer.isView(init.body);
		if (!headers.has("Content-Type") && !isBinaryOrForm) {
			headers.set("Content-Type", "application/json");
		}
		headers.set("X-Client-Platform", this.platform);

		const token = this.getToken?.();
		if (token) {
			headers.set("Authorization", `Bearer ${token}`);
		}

		return fetch(`${this.baseUrl}${path}`, { ...init, headers });
	}

	async request<T>(
		path: string,
		init: RequestInit = {},
		options: ApiRequestOptions & RawRequestOptions = {},
	): Promise<T> {
		let response = await this.send(path, init);
		// The access token only lasts 15 minutes; try once with the refreshed token before giving up.
		const isAuthEntry = /^\/auth\/(login|register|refresh|logout|mfa\/verify|activate|ppdb-register)$/.test(path);
		const allowRefresh = options.refresh !== false;
		if (
			response.status === 401 &&
			!isAuthEntry &&
			allowRefresh &&
			this.refresh
		) {
			if (await this.refresh()) {
				response = await this.send(path, init);
			}
		}
		// Login can happen before a workspace is created (e.g. after `/setup`):
		// the old token carries no scope yet, so module endpoints answer
		// `NO_ACTIVE_WORKSPACE` even though `/auth/me` already has a context. One
		// refresh issues a token with the scope of the latest context.
		if (
			response.status === 400 &&
			!isAuthEntry &&
			allowRefresh &&
			this.refresh
		) {
			const code = await response
				.clone()
				.json()
				.then((body) => (body as { error?: ApiErrorBody } | null)?.error?.code)
				.catch(() => undefined);
			if (code === "NO_ACTIVE_WORKSPACE" && (await this.refresh())) {
				response = await this.send(path, init);
			}
		}

		if (options.raw) return response as unknown as T;
		if (options.unwrap === false) {
			// The raw API body `{ data, error }` (e.g. the login route that reads the MFA `challenge`).
			const body = (await response.json().catch(() => null)) as {
				data?: T;
				error?: ApiErrorBody;
			} | null;
			if (!response.ok) {
				const errBody: ApiErrorBody = body?.error ?? {
					code: "HTTP_ERROR",
					message: `Permintaan gagal dengan status ${response.status}.`,
					trace_id: "unknown",
				};
				const error = new EdutrenApiError(response.status, errBody);
				this.onError?.(error);
				throw error;
			}
			return body as T;
		}
		const json = (await response.json().catch(() => null)) as {
			data?: T;
			error?: ApiErrorBody;
		} | null;
		if (!response.ok) {
			const errBody: ApiErrorBody = json?.error ?? {
				code: "HTTP_ERROR",
				message: `Permintaan gagal dengan status ${response.status}.`,
				trace_id: "unknown",
			};
			const error = new EdutrenApiError(response.status, errBody);
			this.onError?.(error);
			throw error;
		}

		// The generic adapter reads `data.data`; other routes are sometimes already `{ data }`.
		if (options.keepError) return json as unknown as T;
		return json?.data as T;
	}

	getBranding<T>() {
		return this.request<T>("/settings/branding");
	}

	/** Sends the license report now and returns the brand it brought. */
	refreshBranding<T>() {
		return this.request<T>("/settings/branding/refresh", { method: "POST" });
	}

	listSettings() {
		return this.request<SettingRow[]>("/settings");
	}

	putSetting(key: SettingKey, value: unknown) {
		return this.request<SettingRow>(`/settings/${encodeURIComponent(key)}`, {
			method: "PUT",
			body: JSON.stringify({ value }),
		});
	}

	deleteSetting(key: SettingKey) {
		return this.request<{ deleted: boolean }>(
			`/settings/${encodeURIComponent(key)}`,
			{
				method: "DELETE",
			},
		);
	}

	// --- Jalur generik (adapter tabel, komponen referensi/pemilih) ---
	/** Raw GET/POST/PATCH/DELETE on a path relative to `/api/v1` (e.g. `/rows/<module>/<table>`). */
	api<T = unknown>(
		path: string,
		init: RequestInit = {},
		options: RawRequestOptions = {},
	): Promise<T> {
		return this.request<T>(path.replace(/^\/api\/v1/, ""), init, options);
	}

	/** `GET <path>?<query>` dengan hasil utuh `{ data, error }` (adapter generik). */
	apiList<T = unknown>(path: string, query = ""): Promise<T> {
		const clean = path.replace(/^\/api\/v1/, "");
		const sep = clean.includes("?") ? "&" : "?";
		return this.request<T>(
			query ? `${clean}${sep}${query}` : clean,
			{},
			{ keepError: true },
		);
	}

	/**
	 * Downloads a whole paginated CSV export: follows the `X-Next-Cursor` header
	 * and joins the pages into one text (the header row only on the first page).
	 */
	async exportCsvAll(exportPath: string, maxPages = 1000): Promise<string> {
		const clean = exportPath.replace(/^\/api\/v1/, "");
		const sep = clean.includes("?") ? "&" : "?";
		let cursor: string | null = null;
		let seenCursor: string | null = null;
		let out = "";
		for (let page = 0; page < maxPages; page++) {
			const query: string = `limit=100${cursor ? `&cursor=${encodeURIComponent(cursor)}` : ""}`;
			const res: Response = await this.request<Response>(
				`${clean}${sep}${query}`,
				{ headers: { Accept: "text/csv" } },
				{ raw: true },
			);
			if (!res.ok) {
				throw new Error(`Ekspor gagal (status ${res.status}).`);
			}
			const text = await res.text();
			if (page === 0) {
				out = text;
			} else {
				const newline = text.indexOf("\n");
				out += newline >= 0 ? text.slice(newline + 1) : "";
			}
			cursor = res.headers.get("x-next-cursor");
			if (!cursor || cursor === seenCursor) return out;
			seenCursor = cursor;
		}
		throw new Error("Ekspor terlalu besar: batas halaman tercapai.");
	}

	/** `GET <path>/<id>` dengan hasil utuh `{ data, error }` (adapter generik). */
	apiGet<T = unknown>(path: string, id: string): Promise<T> {
		return this.request<T>(
			`${path.replace(/^\/api\/v1/, "")}/${encodeURIComponent(id)}`,
			{},
			{ keepError: true },
		);
	}

	/** Authenticated binary fetch (PDF, DOCX, CSV) with automatic access-token refresh on 401. */
	async apiBlob(path: string, init: RequestInit = {}): Promise<Blob> {
		const res = await this.request<Response>(
			path.replace(/^\/api\/v1/, ""),
			init,
			{ raw: true },
		);
		if (!res.ok) {
			const text = await res.text().catch(() => "");
			let msg = `Permintaan gagal dengan status ${res.status}.`;
			let code = `HTTP_${res.status}`;
			if (text) {
				try {
					const parsed = JSON.parse(text) as { error?: ApiErrorBody; message?: string };
					code = parsed.error?.code ?? code;
					msg = parsed.error?.message ?? parsed.message ?? msg;
				} catch {
					msg = text.slice(0, 240);
				}
			}
			const err = new EdutrenApiError(res.status, {
				code,
				message: msg,
				trace_id: "unknown",
			});
			this.onError?.(err);
			throw err;
		}
		return res.blob();
	}

	downloadLetterPdf(id: string): Promise<Blob> {
		return this.apiBlob(`/letters/${encodeURIComponent(id)}/pdf`);
	}

	downloadLetterDocx(id: string): Promise<Blob> {
		return this.apiBlob(`/letters/${encodeURIComponent(id)}/docx`);
	}

	exportLettersCsv(): Promise<Blob> {
		return this.apiBlob("/letters/export");
	}

	downloadBackupZip(id: string): Promise<Blob> {
		return this.apiBlob(`/backups/${encodeURIComponent(id)}/download`);
	}

	downloadIdCardSheetPdf(payload: {
		card_ids: string[];
		sheet_width_mm?: number;
		sheet_height_mm?: number;
		margin_mm?: number;
		card_width_mm?: number;
		card_height_mm?: number;
		gap_mm?: number;
		cut_marks?: boolean;
		include_back?: boolean;
		accent_hex?: string;
	}): Promise<Blob> {
		return this.apiBlob("/id_cards/sheet-pdf", {
			method: "POST",
			headers: { "content-type": "application/json" },
			body: JSON.stringify(payload),
		});
	}

	verifyCheckFileByToken<T = Record<string, unknown>>(
		token: string,
		file: Blob | ArrayBuffer,
	): Promise<T> {
		return this.request<T>(
			`/public/verify/token/${encodeURIComponent(token)}/check-file`,
			{
				method: "POST",
				headers: { "content-type": "application/octet-stream" },
				body: file,
			},
			{ refresh: false },
		);
	}

	/** Panggilan tulis generik; mengembalikan status + data utuh (kode idempotensi otomatis). */
	async apiWrite<T = unknown>(
		path: string,
		init: RequestInit = {},
	): Promise<{ status: number; data: T }> {
		const method = (init.method ?? "GET").toUpperCase();
		const write =
			method === "POST" ||
			method === "PUT" ||
			method === "PATCH" ||
			method === "DELETE";
		const headers = new Headers(init.headers);
		headers.set("content-type", "application/json");
		if (write && !headers.has("idempotency-key")) {
			headers.set("idempotency-key", randomUuid());
		}
		const res = await this.request<Response>(
			path.replace(/^\/api\/v1/, ""),
			{ ...init, headers },
			{ raw: true },
		);
		const status = res.status;
		const text = await res.text();
		let body: Record<string, unknown> = {};
		if (text) {
			try {
				body = JSON.parse(text) as Record<string, unknown>;
			} catch {
				// A body rejection by the server (e.g. an Axum 422) is not JSON; make sure
				// users never see the parser error "Unexpected token".
				body = res.ok
					? {}
					: {
							message:
								status === 422
									? "Data yang dikirim tidak sesuai format server; periksa kembali isian formulir."
									: text.slice(0, 300),
						};
			}
		}
		if (!res.ok) {
			const err = (body.error as Record<string, unknown> | undefined) ?? body;
			const code = String(err.code ?? `HTTP_${status}`);
			const message = String(
				err.message ?? res.statusText ?? "Permintaan gagal.",
			);
			const apiError = new EdutrenApiError(status, {
				code,
				message,
				trace_id: String(err.trace_id ?? "unknown"),
				field_errors: Array.isArray(err.field_errors)
					? (err.field_errors as ApiFieldError[])
					: undefined,
			});
			this.onError?.(apiError);
			throw apiError;
		}
		return { status, data: (body.data !== undefined ? body.data : body) as T };
	}

	// --- Document numbering (K-51/K-53) ---
	listNumberFormats() {
		return this.request<NumberFormat[]>("/number-formats");
	}

	createNumberFormat(payload: NumberFormatInput) {
		return this.request<NumberFormat>("/number-formats", {
			method: "POST",
			body: JSON.stringify(payload),
		});
	}

	updateNumberFormat(id: string, payload: NumberFormatInput) {
		return this.request<NumberFormat>(
			`/number-formats/${encodeURIComponent(id)}`,
			{ method: "PATCH", body: JSON.stringify(payload) },
		);
	}

	deleteNumberFormat(id: string) {
		return this.request<{ deleted: boolean }>(
			`/number-formats/${encodeURIComponent(id)}`,
			{ method: "DELETE" },
		);
	}

	previewNumberFormat(payload: {
		pattern: string;
		seq: number;
		padding: number;
	}) {
		return this.request<{ preview: string }>("/number-formats/preview", {
			method: "POST",
			body: JSON.stringify(payload),
		});
	}

	// --- Notifications & approvals (header, bell, inbox) ---
	listNotifications() {
		return this.request<NotificationDto[]>("/notifications");
	}

	listNotificationPreferences() {
		return this.request<unknown>("/notifications/preferences");
	}

	updateNotificationPreferences(payload: unknown) {
		return this.request<unknown>("/notifications/preferences", {
			method: "PUT",
			body: JSON.stringify(payload),
		});
	}

	markNotificationRead(id: string) {
		return this.request<unknown>(
			`/notifications/${encodeURIComponent(id)}/read`,
			{ method: "POST" },
		);
	}

	markAllNotificationsRead() {
		return this.request<unknown>("/notifications/read-all", {
			method: "POST",
		});
	}

	listApprovals() {
		return this.request<Record<string, unknown>[]>("/approvals");
	}

	// --- Home, announcements, dashboard ---
	dashboard() {
		return this.request<Record<string, unknown>>("/dashboard");
	}

	announcements() {
		return this.request<AnnouncementDto[]>("/announcements");
	}

	reportPeriods() {
		return this.request<ReportPeriodDto[]>("/academic/report-periods");
	}

	// --- Kapabilitas & katalog ---
	sharingDatasets() {
		return this.request<SharingDatasetDto[]>("/sharing/datasets");
	}

	mobileFeaturePolicies() {
		return this.request<Record<string, unknown>[]>("/mobile/feature-policies");
	}

	mobileOtaChannels() {
		return this.request<Record<string, unknown>[]>("/mobile/ota-channels");
	}

	// --- Personal files of a person (NIK) ---
	personDocuments(personId: string) {
		return this.request<PersonDocumentDto[]>(
			`/persons/${encodeURIComponent(personId)}/documents`,
		);
	}

	/** F1.06: upload a private file (KTP, KK, diploma, receipt, attachment). */
	uploadPrivateFile(payload: {
		purpose:
			| "PERSON_DOCUMENT"
			| "EMPLOYEE_DOCUMENT"
			| "EXPENSE_RECEIPT"
			| "APPLICANT_ATTACHMENT"
			| "ACADEMIC_ATTACHMENT"
			| "LETTER_ATTACHMENT";
		file_name: string;
		mime_type: string;
		content_base64: string;
	}) {
		return this.request<PrivateFileDto>("/files", {
			method: "POST",
			body: JSON.stringify(payload),
		});
	}

	/** Temporary download link (valid for at most 10 minutes). */
	privateFileLink(fileId: string) {
		return this.request<{ url: string; expires_at: string }>(
			`/files/${encodeURIComponent(fileId)}/link`,
			{ method: "POST" },
		);
	}

	uploadPersonDocument(
		personId: string,
		payload: {
			kind: string;
			file_key: string;
			file_name: string;
			mime_type: string;
			size_bytes: number;
		},
	) {
		return this.request<PersonDocumentDto>(
			`/persons/${encodeURIComponent(personId)}/documents`,
			{ method: "POST", body: JSON.stringify(payload) },
		);
	}

	verifyPersonDocument(
		personId: string,
		docId: string,
		payload: { status: "VERIFIED" | "REJECTED"; note: string | null },
	) {
		return this.request<PersonDocumentDto>(
			`/persons/${encodeURIComponent(personId)}/documents/${encodeURIComponent(docId)}/verify`,
			{ method: "PATCH", body: JSON.stringify(payload) },
		);
	}

	deletePersonDocument(personId: string, docId: string) {
		return this.request<{ deleted: boolean }>(
			`/persons/${encodeURIComponent(personId)}/documents/${encodeURIComponent(docId)}`,
			{ method: "DELETE" },
		);
	}

	// --- Portal & referensi ---
	portalGet<T = unknown>(path: string) {
		return this.request<T>(`/portal${path}`);
	}

	referenceList<T = unknown>(path: string, query: string) {
		return this.request<T>(`${path}?${query}`);
	}

	referenceGet<T = unknown>(path: string) {
		return this.request<T>(path);
	}

	// --- SSO klien (otorisasi OAuth/OIDC) ---
	ssoAuthorize(query: string) {
		return this.request<{ code?: string; state?: string }>(
			`/sso/authorize?${query}`,
			{},
			{ unwrap: false },
		);
	}

	// --- Person lookup by NIK ---
	personLookupByNik(nik: string) {
		return this.request<PersonLookup | null>(
			`/persons/lookup-nik?nik=${encodeURIComponent(nik)}`,
		);
	}

	/** Identity behind the signed-in account; `null` when the admin has not linked one yet. */
	ownPerson() {
		return this.request<PersonLookup | null>("/persons/me");
	}

	// --- Custom roles & approval policies ---
	listCustomRoles() {
		return this.request<CustomRoleDto[]>("/roles/custom");
	}

	createCustomRole(payload: CustomRoleInput) {
		return this.request<CustomRoleDto>("/roles/custom", {
			method: "POST",
			body: JSON.stringify(payload),
		});
	}

	deleteCustomRole(id: string) {
		return this.request<{ deleted: boolean }>(
			`/roles/custom/${encodeURIComponent(id)}`,
			{ method: "DELETE" },
		);
	}

	listApprovalPolicies() {
		return this.request<ApprovalPolicyDto[]>("/approval-policies");
	}

	createApprovalPolicy(payload: ApprovalPolicyInput) {
		return this.request<ApprovalPolicyDto>("/approval-policies", {
			method: "POST",
			body: JSON.stringify(payload),
		});
	}

	deleteApprovalPolicy(id: string) {
		return this.request<{ deleted: boolean }>(
			`/approval-policies/${encodeURIComponent(id)}`,
			{ method: "DELETE" },
		);
	}

	roleFeatureGrantsList(roleCode: string) {
		return this.request<FeatureGrantDto[]>(
			`/roles/${encodeURIComponent(roleCode)}/features`,
		);
	}

	roleFeatureGrants(roleCode: string, grants: unknown[]) {
		return this.request<unknown>(
			`/roles/${encodeURIComponent(roleCode)}/features`,
			{ method: "PUT", body: JSON.stringify({ grants }) },
		);
	}

	// --- Sharing policies ---
	listSharingPolicies() {
		return this.request<SharingPolicyDto[]>("/sharing/policies");
	}

	createSharingPolicy(payload: SharingPolicyInput) {
		return this.request<SharingPolicyDto>("/sharing/policies", {
			method: "POST",
			body: JSON.stringify(payload),
		});
	}

	approveSharingPolicy(id: string) {
		return this.request<SharingPolicyDto>(
			`/sharing/policies/${encodeURIComponent(id)}/approve`,
			{ method: "POST" },
		);
	}

	revokeSharingPolicy(id: string) {
		return this.request<SharingPolicyDto>(
			`/sharing/policies/${encodeURIComponent(id)}/revoke`,
			{ method: "POST" },
		);
	}

	// --- Mobile feature policies & OTA channels ---
	createMobileFeaturePolicy(payload: unknown) {
		return this.request<Record<string, unknown>>("/mobile/feature-policies", {
			method: "PUT",
			body: JSON.stringify(payload),
		});
	}

	deleteMobileFeaturePolicy(id: string) {
		return this.request<{ deleted: boolean }>(
			`/mobile/feature-policies/${encodeURIComponent(id)}`,
			{ method: "DELETE" },
		);
	}

	createMobileOtaChannel(payload: unknown) {
		return this.request<Record<string, unknown>>("/mobile/ota-channels", {
			method: "PUT",
			body: JSON.stringify(payload),
		});
	}

	deleteMobileOtaChannel(id: string) {
		return this.request<{ deleted: boolean }>(
			`/mobile/ota-channels/${encodeURIComponent(id)}`,
			{ method: "DELETE" },
		);
	}

	// --- Audit with free-form queries ---
	auditLogs(query = "limit=200") {
		return this.request<Record<string, unknown>[]>(`/audit-logs?${query}`);
	}

	/** Halaman log audit keyset: `{ data, meta.next_cursor }` utuh. */
	auditLogsPage(query = "limit=200") {
		return this.request<{
			data: Record<string, unknown>[];
			meta?: { next_cursor?: string | null; has_more?: boolean };
		}>(`/audit-logs?${query}`, {}, { keepError: true });
	}

	// --- Entitas & referensi ---
	studentsSearch(q: string) {
		return this.request<Record<string, unknown>[]>(
			`/students?q=${encodeURIComponent(q)}`,
		);
	}

	employeesSearch(q: string) {
		return this.request<Record<string, unknown>[]>(
			`/employees?q=${encodeURIComponent(q)}`,
		);
	}

	// --- Publik ---
	publicHostContext(host: string, path?: string) {
		const qs = new URLSearchParams({ host });
		if (path) qs.set("path", path);
		return this.request<Record<string, unknown>>(
			`/public/host-context?${qs.toString()}`,
		);
	}

	publicSsoUpstreams(host: string) {
		return this.request<
			{ provider: string; label: string; password_url: string }[]
		>(
			`/public/sso/upstreams?host=${encodeURIComponent(host)}`,
		);
	}

	// `unwrap: false` → server mengirim `{ data }` / `{ error, challenge }` mentah.
	publicSsoRedeem(ticket: string) {
		return this.request<Record<string, unknown>>(
			"/public/sso/upstreams/redeem",
			{ method: "POST", body: JSON.stringify({ ticket }) },
			{ unwrap: false, refresh: false },
		);
	}

	publicSsoStart(provider: string, host: string) {
		return this.request<{ authorize_url?: string }>(
			`/public/sso/upstream/${encodeURIComponent(provider)}/start?host=${encodeURIComponent(host)}`,
		);
	}

	verifyCheckFile(docId: string, init: RequestInit) {
		return this.request<unknown>(
			`/public/verify/${encodeURIComponent(docId)}/check-file`,
			init,
		);
	}

	// Public: used by the layout for the maintenance banner.
	systemStatus() {
		return this.request<SystemStatus>("/system/status");
	}

	mfaStatus() {
		return this.request<MfaStatus>("/auth/mfa/status");
	}

	mfaEnroll(payload: { challenge?: string } = {}) {
		return this.request<MfaEnrollResult>("/auth/mfa/enroll", {
			method: "POST",
			body: JSON.stringify(payload),
		});
	}

	mfaVerify(payload: { challenge?: string; code: string }) {
		return this.request<AuthTokenResponse>("/auth/mfa/verify", {
			method: "POST",
			body: JSON.stringify(payload),
		});
	}

	mfaDisable(payload: { password: string; code: string }) {
		return this.request<boolean>("/auth/mfa/disable", {
			method: "POST",
			body: JSON.stringify(payload),
		});
	}

	mfaPolicy() {
		return this.request<MfaRolePolicy[]>("/auth/mfa/policy");
	}

	updateMfaPolicy(payload: { role_code: string; required: boolean }) {
		return this.request<boolean>("/auth/mfa/policy", {
			method: "PUT",
			body: JSON.stringify(payload),
		});
	}

	setupStatus() {
		return this.request<SetupStatus>("/setup");
	}

	/** Change your own account password; all other sessions are revoked. */
	changePassword(payload: { current_password: string; new_password: string }) {
		return this.request<{ changed: boolean; sessions_revoked: number }>(
			"/auth/password",
			{ method: "POST", body: JSON.stringify(payload) },
		);
	}

	/** The answer is the same whether or not the account exists. */
	forgotPassword(payload: { identifier: string; host?: string }) {
		return this.request<{ message: string }>("/auth/password/forgot", {
			method: "POST",
			body: JSON.stringify(payload),
		});
	}

	checkResetToken(token: string) {
		return this.request<{ valid: boolean }>("/auth/password/reset/check", {
			method: "POST",
			body: JSON.stringify({ token }),
		});
	}

	resetPassword(payload: { token: string; password: string }) {
		return this.request<{ changed: boolean; sessions_revoked: number }>(
			"/auth/password/reset",
			{ method: "POST", body: JSON.stringify(payload) },
		);
	}

	securitySettings() {
		return this.request<SecuritySettingsDto>("/system/security-settings");
	}

	updateSecuritySettings(payload: SecuritySettingsInput) {
		return this.request<SecuritySettingsDto>("/system/security-settings", {
			method: "PUT",
			body: JSON.stringify(payload),
		});
	}

	systemReadiness() {
		return this.request<ReadinessDto>("/system/readiness");
	}

	setup(payload: {
		full_name: string;
		nik: string;
		email: string;
		password: string;
	}) {
		return this.request<AuthTokenResponse>("/setup", {
			method: "POST",
			body: JSON.stringify(payload),
		});
	}

	activate(payload: { token: string; password: string }) {
		return this.request<AuthTokenResponse>("/auth/activate", {
			method: "POST",
			body: JSON.stringify(payload),
		});
	}

	ppdbRegister(payload: {
		full_name: string;
		nik: string;
		email: string;
		password: string;
		institution_id: string;
	}) {
		return this.request<AuthTokenResponse>("/auth/ppdb-register", {
			method: "POST",
			body: JSON.stringify(payload),
		});
	}

	/** Waves an applicant can choose today, with the name of the institution. */
	openAdmission(institutionId: string) {
		return this.request<OpenAdmission>(
			`/public/ppdb/waves?institution_id=${encodeURIComponent(institutionId)}`,
		);
	}

	/** The application of the signed-in applicant; `null` before the form was sent. */
	ownApplication() {
		return this.request<OwnApplication | null>("/public/ppdb/application");
	}

	/** Send the form, or correct it while the committee has not checked it yet. */
	sendApplication(payload: ApplicationInput) {
		return this.request<OwnApplication>("/public/ppdb/application", {
			method: "PUT",
			body: JSON.stringify(payload),
		});
	}

	/** `portal`: also list parent and student accounts of the institution. */
	listUsers(options: { portal?: boolean } = {}) {
		return this.request<ManagedUser[]>(
			`/auth/users${options.portal ? "?portal=true" : ""}`,
		);
	}

	/** One-time link an admin hands over to someone who cannot open their email. */
	createPasswordReset(userId: string) {
		return this.request<{ reset_token: string; expires_at: string }>(
			`/auth/users/${encodeURIComponent(userId)}/password-reset`,
			{ method: "POST" },
		);
	}

	/** Roles whose module is active in the active workspace. */
	listRoles() {
		return this.request<RoleSpec[]>("/roles");
	}

	workspaceOptions() {
		return this.request<WorkspaceOptions>("/workspace-options");
	}

	inspectLicense(token: string) {
		return this.request<LicenseEntityInfo>("/license/inspect", {
			method: "POST",
			body: JSON.stringify({ token }),
		});
	}

	listFoundationLicenseInstitutions() {
		return this.request<LicenseChildInstitution[]>(
			"/foundation/license-institutions",
		);
	}

	/** License status of each workspace token (admin): development mode, reports, updates. */
	licenseStatus() {
		return this.request<LicenseStatus>("/license-status");
	}

	/** Replace the workspace license token (admin), e.g. after the token is revoked or extended. */
	replaceLicenseToken(token: string) {
		return this.request<LicenseStatus>("/license-status/token", {
			method: "POST",
			body: JSON.stringify({ token }),
		});
	}

	/** Idempotently populate sample data in a development-licensed workspace. */
	seedDummyData() {
		return this.request<DevSeedSummary>("/dev-seed", {
			method: "POST",
		});
	}

	inviteUser(payload: {
		full_name: string;
		nik: string;
		email: string;
		role_code: string;
	}) {
		return this.request<ActivationToken>("/auth/users", {
			method: "POST",
			body: JSON.stringify(payload),
		});
	}

	updateMembershipRole(membershipId: string, roleCode: string) {
		return this.request<ManagedUser>(
			`/auth/memberships/${encodeURIComponent(membershipId)}`,
			{
				method: "PATCH",
				body: JSON.stringify({ role_code: roleCode }),
			},
		);
	}

	/** Add a role to an existing member; the old role stays in effect. */
	addMembershipRole(userId: string, roleCode: string) {
		return this.request<ManagedUser>(
			`/auth/users/${encodeURIComponent(userId)}/memberships`,
			{
				method: "POST",
				body: JSON.stringify({ role_code: roleCode }),
			},
		);
	}

	/** End one role assignment; the user's other roles are not touched. */
	removeMembership(membershipId: string) {
		return this.request<{
			deleted: boolean;
			membership_id: string;
			role_code: string;
		}>(`/auth/memberships/${encodeURIComponent(membershipId)}`, {
			method: "DELETE",
		});
	}

	reissueActivation(userId: string) {
		return this.request<ActivationToken>(
			`/auth/users/${encodeURIComponent(userId)}/activation`,
			{
				method: "POST",
			},
		);
	}

	login(payload: { identifier: string; password: string }) {
		return this.request<AuthTokenResponse>("/auth/login", {
			method: "POST",
			body: JSON.stringify(payload),
		});
	}

	refreshToken(refreshToken: string) {
		return this.request<AuthTokenResponse>("/auth/refresh", {
			method: "POST",
			body: JSON.stringify({ refresh_token: refreshToken }),
		});
	}

	logout() {
		return this.request<boolean>("/auth/logout", { method: "POST" });
	}

	switchContext(membershipId: string) {
		return this.request<AuthTokenResponse>("/auth/switch-context", {
			method: "POST",
			body: JSON.stringify({ membership_id: membershipId }),
		});
	}

	me() {
		return this.request<MeResponse>("/auth/me");
	}

	createFoundation(payload: {
		code: string;
		name: string;
		address?: string;
		edutren_token: string;
		use_dummy_data?: boolean;
	}) {
		return this.request<FoundationDto>("/foundations", {
			method: "POST",
			body: JSON.stringify(payload),
		});
	}

	createInstitution(payload: {
		code: string;
		name: string;
		category: string;
		sub_type?: string;
		reg_number?: string;
		npsn?: string;
		nsm?: string;
		nspp?: string;
		nsmd?: string;
		diniyah_type?: string;
		parent_institution_id?: string;
		calendar?: string;
		edutren_token?: string;
		/** Kapabilitas operasional awal. */
		capabilities?: string[];
		use_dummy_data?: boolean;
	}) {
		return this.request<InstitutionDto>("/institutions", {
			method: "POST",
			body: JSON.stringify(payload),
		});
	}

	listFoundationInstitutions(foundationId: string) {
		return this.request<InstitutionDto[]>(
			`/foundations/${encodeURIComponent(foundationId)}/institutions`,
		);
	}

	listApps() {
		return this.request<AppCatalogItem[]>("/apps");
	}

	getFoundationModuleOverview() {
		return this.request<FoundationModuleOverview>("/apps/foundation-overview");
	}

	/** Web menus and pages of the modules active in the token's workspace. */
	listModuleUi() {
		return this.request<ModuleUi[]>("/apps/ui");
	}

	// Payment channels follow the module that provides `payments.gateway`.
	getPaymentChannels() {
		return this.request<{ channels: string[]; unavailable: string[] }>(
			"/invoicing/payment-channels",
		);
	}

	installApp(code: string) {
		return this.request<InstallModuleResult>(
			`/apps/${encodeURIComponent(code)}/install`,
			{
				method: "POST",
			},
		);
	}

	// Module packages per institution category.
	getModuleBundle() {
		return this.request<ModuleBundle | null>("/apps/bundle");
	}

	installModuleBundle() {
		return this.request<{
			bundle: string;
			installed_modules: string[];
			skipped: string[];
		}>("/apps/bundle/install", { method: "POST" });
	}

	// Module operations — history and preview (dry-run).
	listModuleOperations() {
		return this.request<ModuleOperation[]>("/apps/operations");
	}

	previewModuleOperation(payload: {
		action: "INSTALL" | "DISABLE";
		targets?: string[];
		group?: string;
	}) {
		return this.request<ModuleOperationPreview>("/apps/operations/preview", {
			method: "POST",
			body: JSON.stringify(payload),
		});
	}

	// Module groups (installed/uninstalled together).
	listModuleGroups() {
		return this.request<ModuleGroup[]>("/apps/groups");
	}

	installModuleGroup(code: string) {
		return this.request<GroupOperationResult>(
			`/apps/groups/${encodeURIComponent(code)}/install`,
			{
				method: "POST",
			},
		);
	}

	disableModuleGroup(code: string) {
		return this.request<GroupOperationResult>(
			`/apps/groups/${encodeURIComponent(code)}/disable`,
			{
				method: "POST",
			},
		);
	}

	// Institution type taxonomy + operational capabilities.
	listInstitutionTypes() {
		return this.request<InstitutionTypeDto[]>("/institution-types");
	}

	getInstitutionCapabilities(institutionId: string) {
		return this.request<{
			institution_type: string | null;
			capabilities: string[];
		}>(`/institutions/${encodeURIComponent(institutionId)}/capabilities`);
	}

	updateInstitutionCapabilities(institutionId: string, capabilities: string[]) {
		return this.request<{
			institution_type: string | null;
			capabilities: string[];
		}>(`/institutions/${encodeURIComponent(institutionId)}/capabilities`, {
			method: "PUT",
			body: JSON.stringify({ capabilities }),
		});
	}

	listModuleBinaries() {
		return this.request<ModuleBinaryStatus[]>("/system/modules");
	}

	installModuleBinary(service: string) {
		return this.request<ModuleBinaryAction>(
			`/system/modules/${encodeURIComponent(service)}/install`,
			{
				method: "POST",
			},
		);
	}

	uninstallModuleBinary(service: string) {
		return this.request<ModuleBinaryAction>(
			`/system/modules/${encodeURIComponent(service)}/uninstall`,
			{
				method: "POST",
			},
		);
	}

	getModulePlacements() {
		return this.request<ModulePlacementSettings>("/system/placements");
	}

	updateModulePlacements(payload: {
		placements: Array<{ service: string; base_url: string | null }>;
	}) {
		return this.request<ModulePlacementSettings>("/system/placements", {
			method: "PUT",
			body: JSON.stringify(payload),
		});
	}

	restartServer() {
		return this.request<{ restarting: boolean }>("/system/restart", {
			method: "POST",
		});
	}

	disableApp(code: string) {
		return this.request<{ disabled: string }>(
			`/apps/${encodeURIComponent(code)}/disable`,
			{
				method: "POST",
			},
		);
	}

	/** Uninstall a module (F2.01). Rejected with 409 MODULE_HAS_DATA when the module still has data. */
	uninstallApp(code: string) {
		return this.request<{ uninstalled: string }>(
			`/apps/${encodeURIComponent(code)}`,
			{
				method: "DELETE",
			},
		);
	}

	getDomains() {
		return this.request<DomainSettings>("/domains");
	}

	// Public: used by the login page for the cross-subdomain session cookie.
	getPublicDomainCookie(host: string) {
		return this.request<{ cookie_domain: string | null }>(
			`/public/domain-cookie?host=${encodeURIComponent(host)}`,
		);
	}

	updateDomains(payload: {
		mode: "SINGLE" | "SUBDOMAIN";
		domain: string;
		modules?: Array<{ module_code: string; subdomain: string }>;
		groups?: Array<{ group_code: string; subdomain: string }>;
	}) {
		return this.request<DomainSettings>("/domains", {
			method: "PUT",
			body: JSON.stringify(payload),
		});
	}

	listDomainBindings() {
		return this.request<DomainBinding[]>("/domains/bindings");
	}

	createDomainBinding(payload: {
		target_type: "WORKSPACE" | "GROUP" | "MODULE";
		target_code?: string;
		hostname: string;
		path_prefix?: string;
	}) {
		return this.request<DomainBinding>("/domains/bindings", {
			method: "POST",
			body: JSON.stringify(payload),
		});
	}

	verifyDomainBinding(id: string) {
		return this.request<DomainBinding>(
			`/domains/bindings/${encodeURIComponent(id)}/verify`,
			{
				method: "POST",
			},
		);
	}

	listModule(code: string) {
		return this.request<ModuleRecord[]>(`/${encodeURIComponent(code)}`);
	}

	createModule(code: string, payload: Record<string, unknown>) {
		return this.request<ModuleRecord>(`/${encodeURIComponent(code)}`, {
			method: "POST",
			body: JSON.stringify(payload),
		});
	}

	moduleAction(
		code: string,
		id: string,
		action: string,
		payload?: Record<string, unknown>,
	) {
		return this.request<unknown>(
			`/${encodeURIComponent(code)}/${encodeURIComponent(id)}/${encodeURIComponent(action)}`,
			{
				method: "POST",
				body: payload ? JSON.stringify(payload) : undefined,
			},
		);
	}

	moduleFileUrl(code: string, id: string, file: string) {
		return `${this.baseUrl}/${encodeURIComponent(code)}/${encodeURIComponent(id)}/${encodeURIComponent(file)}`;
	}
}

export interface ModuleRecord {
	id: string;
	[key: string]: unknown;
}

/** Workspace settings allowed by the backend (K-51 allowlist). */
export type SettingKey =
	| "notification_digest"
	| "session_timeout_minutes"
	| "maintenance_banner"
	| "print_profile";

export interface SettingRow {
	setting_key: string;
	value: unknown;
	updated_at: string;
}

export interface SystemStatus {
	maintenance_banner: string | null;
}

/** MFA status of the signed-in account (`GET /auth/mfa/status`). */
export interface MfaStatus {
	enabled: boolean;
	required_by_policy: boolean;
	recovery_codes_left: number;
}

/** Per-role MFA policy of the workspace (`GET /auth/mfa/policy`). */
export interface MfaRolePolicy {
	role_code: string;
	required: boolean;
}

export interface MfaEnrollResult {
	secret: string;
	otpauth_url: string;
	recovery_codes: string[];
}

/** One setting key specification for the UI (mirror of `settings::SETTING_KEYS`). */
export interface SettingKeySpec {
	key: SettingKey;
	label: string;
	kind: "BOOLEAN" | "INTEGER" | "TEXT";
	min?: number;
	max?: number;
	max_len?: number;
	reader: string;
	hint: string;
}

/** Saved numbering format (`core_number_formats`, K-51/K-53). */
export interface NumberFormat {
	id: string;
	subject: string;
	kind: string | null;
	pattern: string;
	reset_period: string;
	padding: number;
	next_value: number;
	description: string | null;
}

export interface NumberFormatInput {
	subject: string;
	kind: string | null;
	pattern: string;
	reset_period: string;
	padding: number;
	next_value: number;
	description: string | null;
}

export interface PersonDocumentDto {
	id: string;
	person_id: string;
	kind: string;
	file_key: string;
	file_name: string;
	mime_type: string;
	size_bytes: number;
	status: string;
	verified_by: string | null;
	verified_at: string | null;
	note: string | null;
	created_at: string;
}

export interface AdmissionWave {
	id: string;
	name: string;
	track: string;
	closes_on: string;
	form_fee_minor: number;
}

export interface OpenAdmission {
	institution_name: string;
	waves: AdmissionWave[];
}

export interface ApplicationInput {
	wave_id: string;
	birth_date: string;
	gender: string | null;
	origin_school: string | null;
	guardian_name: string;
	guardian_phone: string;
}

export interface OwnApplication extends ApplicationInput {
	id: string;
	registration_number: string;
	wave_name: string;
	full_name: string;
	status: string;
	created_at: string;
}

export interface PersonLookup {
	id: string;
	full_name?: string;
	birth_place?: string | null;
	birth_date?: string | null;
	nik?: string;
}

export interface CustomRoleDto {
	id: string;
	code: string;
	label: string;
	description?: string | null;
	permissions?: string[];
}

export interface CustomRoleInput {
	code?: string;
	label: string;
	description?: string | null;
	permissions: string[];
}

export interface ApprovalPolicyDto {
	id: string;
	feature_key: string;
	actions: string[];
	approver_roles: string[];
	is_active: boolean;
}

export interface ApprovalPolicyInput {
	feature_key: string;
	actions: string[];
	approver_roles: string[];
	is_active: boolean;
}

export interface FeatureGrantDto {
	feature_key: string;
	can_view: boolean;
	can_create: boolean;
	can_edit: boolean;
	can_delete: boolean;
}

export interface NotificationDto {
	id: string;
	kind: string;
	title: string;
	body: string | null;
	link: string | null;
	read_at: string | null;
	created_at: string;
	[key: string]: unknown;
}

export interface SharingDatasetDto {
	id: string;
	classification: string;
	modes: string[];
	maskable: string[];
	supported: boolean;
}

export interface SharingPolicyDto {
	id: string;
	dataset_id: string;
	owner_scope_type: string;
	owner_scope_id: string;
	grantee_scope_type: string;
	grantee_scope_id: string;
	mode: string;
	mask_columns: string[];
	owner_approved_at: string | null;
	grantee_approved_at: string | null;
	revoked_at: string | null;
}

export interface SharingPolicyInput {
	dataset_id: string;
	mode: string;
	mask_columns: string[];
	grantee_scope_id?: string;
}

export interface AnnouncementDto {
	id: string;
	title: string;
	body: string;
	audience: string;
	published_at: string | null;
}

export interface ReportPeriodDto {
	id: string;
	name: string;
	report_type: string;
	semester: string;
	status: string;
}
