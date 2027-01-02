// Wire types of the Edutren API: request and response shapes only, no runtime code.
// edutren-mobile copies this file verbatim (scripts/sync-api-types.mjs), so keep it
// free of imports and of anything that needs the browser.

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
	/** Minutes without activity after which the workspace signs out; empty = never. */
	idle_limit_minutes?: number | null;
	/** Set while an administrator works in this account. */
	impersonation?: Impersonation | null;
}

export interface Impersonation {
	admin_name: string;
	reason: string;
	expires_at: string;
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
	/** The server can be restarted from the web. */
	restartable: boolean;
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
	/** The person whose records the account sees as its own; `null` until linked. */
	person_id?: string | null;
	person_name?: string | null;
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
	guardians: number;
	classes: number;
	lessons: number;
	invoices: number;
	other_records: number;
	/** Parts left out because the workspace already has its own data there. */
	skipped: string[];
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
	/** Academic year the applicant enters. */
	academic_year: string | null;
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
	academic_year: string | null;
	full_name: string;
	status: string;
	created_at: string;
	/** What the wave asks for the form; 0 when it is free. */
	form_fee_minor: number;
	fee_status: "UNPAID" | "PENDING" | "PAID" | "REJECTED";
	/** Why the proof was refused. */
	fee_reason: string | null;
	/** Where to transfer the fee while it is due. */
	pay_to: PayToAccount[];
}

/** A bank account payers transfer to. */
export interface PayToAccount {
	id: string;
	bank_name: string;
	account_number: string;
	account_holder: string;
	note: string | null;
	/** The Foundation's account stands in because the institution has none of its own. */
	from_foundation: boolean;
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
	pinned: boolean;
	published_at: string | null;
	created_at: string;
}

export interface ReportPeriodDto {
	id: string;
	name: string;
	report_type: string;
	semester: string;
	status: string;
}
