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

export class PostrenApiError extends Error {
	readonly status: number;
	readonly body: ApiErrorBody;

	constructor(status: number, body: ApiErrorBody) {
		super(body.message);
		this.name = "PostrenApiError";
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
	/** T-246: langkah MFA belum selesai; tukar lewat `/auth/mfa/verify`. */
	mfa_challenge?: string | null;
	/** T-246: peran pengguna mewajibkan MFA tetapi belum didaftarkan. */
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
	mobile_app_enabled: boolean;
	is_superadmin: boolean;
	terminology?: Record<string, unknown>;
	/** Izin efektif peran aktif (`MANAGE`, `APPROVE`, `FINANCE_WRITE`, …). */
	permissions?: string[];
}

export interface SetupStatus {
	needs_setup: boolean;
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
}

export interface RoleSpec {
	code: string;
	label: string;
	/** null = peran inti yang selalu tersedia. */
	module: string | null;
}

export interface WorkspaceOptions {
	can_create_foundation: boolean;
	can_create_standalone_institution: boolean;
	can_create_institution_under_foundation: boolean;
	foundation_exists: boolean;
	standalone_institutions: number;
}

export interface AppCatalogItem {
	code: string;
	/** `domain`, `platform`, atau `connector`. */
	kind?: string;
	name: string;
	summary: string;
	category: string;
	/** core = data pokok, plugin = tambahan. */
	tier: "core" | "plugin";
	depends_on: string[];
	is_enabled: boolean;
	/** T-211/T-281: `required`, `recommended`, `optional`, atau `hidden`. */
	fit?: string;
	/** Kebutuhan kapabilitas lembaga yang belum dipenuhi. */
	unavailable_reason?: string | null;
	/** T-282: termasuk paket yang disarankan untuk kategori lembaga ini. */
	in_bundle?: boolean;
}

/** T-280: jenis lembaga terkontrol. */
export interface InstitutionTypeDto {
	code: string;
	category: string;
	label: string;
}

/** T-282: saran paket modul untuk kategori lembaga. */
export interface ModuleBundle {
	id: string;
	label: string;
	modules: string[];
}

/** T-213: satu operasi siklus hidup modul (tercatat, dapat dipratinjau). */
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

/** T-216: grup modul (paket pasang bersama atau kelompok runtime satu menu). */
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
	/** Nama modul yang dilayani, bukan nama binary. */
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
	subscription_tier: string;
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
	// Perbarui token akses yang kedaluwarsa. Kembalikan true bila token baru tersedia.
	refresh?: () => Promise<boolean>;
}

export class PostrenClient {
	private readonly baseUrl: string;
	private readonly platform: "web" | "android" | "ios";
	private readonly getToken?: () => string | null;
	private readonly refresh?: () => Promise<boolean>;

	constructor(options: ApiClientOptions) {
		this.baseUrl = options.baseUrl.replace(/\/$/, "");
		this.platform = options.platform ?? "web";
		this.getToken = options.getToken;
		this.refresh = options.refresh;
	}

	private async send(path: string, init: RequestInit): Promise<Response> {
		const headers = new Headers(init.headers);
		headers.set("Content-Type", "application/json");
		headers.set("X-Client-Platform", this.platform);

		const token = this.getToken?.();
		if (token) {
			headers.set("Authorization", `Bearer ${token}`);
		}

		return fetch(`${this.baseUrl}${path}`, { ...init, headers });
	}

	async request<T>(path: string, init: RequestInit = {}): Promise<T> {
		let response = await this.send(path, init);
		// Token akses hanya 15 menit; coba sekali dengan token hasil refresh sebelum menyerah.
		const isAuthEntry = /^\/auth\/(login|register|refresh|logout)$/.test(path);
		if (response.status === 401 && !isAuthEntry && this.refresh) {
			if (await this.refresh()) {
				response = await this.send(path, init);
			}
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
			throw new PostrenApiError(response.status, errBody);
		}

		return json?.data as T;
	}

	setupStatus() {
		return this.request<SetupStatus>("/setup");
	}

	setup(payload: { full_name: string; nik: string; email: string; password: string }) {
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

	listUsers() {
		return this.request<ManagedUser[]>("/auth/users");
	}

	/** Peran yang modulnya aktif di ruang kerja aktif. */
	listRoles() {
		return this.request<RoleSpec[]>("/roles");
	}

	workspaceOptions() {
		return this.request<WorkspaceOptions>("/workspace-options");
	}

	inviteUser(payload: { full_name: string; nik: string; email: string; role_code: string }) {
		return this.request<ActivationToken>("/auth/users", {
			method: "POST",
			body: JSON.stringify(payload),
		});
	}

	updateMembershipRole(membershipId: string, roleCode: string) {
		return this.request<ManagedUser>(`/auth/memberships/${membershipId}`, {
			method: "PATCH",
			body: JSON.stringify({ role_code: roleCode }),
		});
	}

	reissueActivation(userId: string) {
		return this.request<ActivationToken>(`/auth/users/${userId}/activation`, {
			method: "POST",
		});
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
		postren_token: string;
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
		governance_mode?: string;
		postren_token?: string;
		yayasan_token?: string;
		/** T-280: kapabilitas operasional awal. */
		capabilities?: string[];
	}) {
		return this.request<InstitutionDto>("/institutions", {
			method: "POST",
			body: JSON.stringify(payload),
		});
	}

	listFoundationInstitutions(foundationId: string) {
		return this.request<InstitutionDto[]>(`/foundations/${foundationId}/institutions`);
	}

	createFoundationIntegrationToken(foundationId: string, publicUrl?: string) {
		return this.request<{ foundation_code: string; token: string }>(
			`/foundations/${foundationId}/integration-token`,
			{
				method: "POST",
				body: JSON.stringify({ public_url: publicUrl }),
			},
		);
	}

	listApps() {
		return this.request<AppCatalogItem[]>("/apps");
	}

	// T-245: kanal bayar mengikuti modul penyedia `payments.gateway`.
	getPaymentChannels() {
		return this.request<{ channels: string[]; unavailable: string[] }>(
			"/invoicing/payment-channels",
		);
	}

	installApp(code: string) {
		return this.request<InstallModuleResult>(`/apps/${code}/install`, {
			method: "POST",
		});
	}

	// T-282: paket modul per kategori lembaga.
	getModuleBundle() {
		return this.request<ModuleBundle | null>("/apps/bundle");
	}

	installModuleBundle() {
		return this.request<{ bundle: string; installed_modules: string[]; skipped: string[] }>(
			"/apps/bundle/install",
			{ method: "POST" },
		);
	}

	// T-213: operasi modul — riwayat dan pratinjau (dry-run).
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

	// T-216: grup modul (pasang/copot bersama).
	listModuleGroups() {
		return this.request<ModuleGroup[]>("/apps/groups");
	}

	installModuleGroup(code: string) {
		return this.request<GroupOperationResult>(`/apps/groups/${code}/install`, {
			method: "POST",
		});
	}

	disableModuleGroup(code: string) {
		return this.request<GroupOperationResult>(`/apps/groups/${code}/disable`, {
			method: "POST",
		});
	}

	// T-280: taksonomi jenis lembaga + kapabilitas operasional.
	listInstitutionTypes() {
		return this.request<InstitutionTypeDto[]>("/institution-types");
	}

	getInstitutionCapabilities(institutionId: string) {
		return this.request<{ institution_type: string | null; capabilities: string[] }>(
			`/institutions/${institutionId}/capabilities`,
		);
	}

	updateInstitutionCapabilities(institutionId: string, capabilities: string[]) {
		return this.request<{ institution_type: string | null; capabilities: string[] }>(
			`/institutions/${institutionId}/capabilities`,
			{ method: "PUT", body: JSON.stringify({ capabilities }) },
		);
	}

	listModuleBinaries() {
		return this.request<ModuleBinaryStatus[]>("/system/modules");
	}

	installModuleBinary(service: string) {
		return this.request<ModuleBinaryAction>(`/system/modules/${service}/install`, {
			method: "POST",
		});
	}

	uninstallModuleBinary(service: string) {
		return this.request<ModuleBinaryAction>(`/system/modules/${service}/uninstall`, {
			method: "POST",
		});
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
		return this.request<{ disabled: string }>(`/apps/${code}/disable`, {
			method: "POST",
		});
	}

	getDomains() {
		return this.request<DomainSettings>("/domains");
	}

	// Publik: dipakai halaman login untuk cookie sesi lintas subdomain.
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
		return this.request<DomainBinding>(`/domains/bindings/${id}/verify`, {
			method: "POST",
		});
	}

	listModule(code: string) {
		return this.request<ModuleRecord[]>(`/${code}`);
	}

	createModule(code: string, payload: Record<string, unknown>) {
		return this.request<ModuleRecord>(`/${code}`, {
			method: "POST",
			body: JSON.stringify(payload),
		});
	}

	moduleAction(code: string, id: string, action: string, payload?: Record<string, unknown>) {
		return this.request<unknown>(`/${code}/${id}/${action}`, {
			method: "POST",
			body: payload ? JSON.stringify(payload) : undefined,
		});
	}

	importModule(code: string, rows: Record<string, string>[]) {
		return this.request<{ submitted: number; inserted: number }>(`/${code}/import`, {
			method: "POST",
			body: JSON.stringify({ rows }),
		});
	}

	moduleFileUrl(code: string, id: string, file: string) {
		return `${this.baseUrl}/${code}/${id}/${file}`;
	}
}

export interface ModuleRecord {
	id: string;
	[key: string]: unknown;
}
