// The Google Workspace endpoints and the rules the screens share.
import type { EdutrenClient } from "@edutren/api-client";
import type { Tone } from "../../../shared/core/index";

export type PersonRole = "STUDENT" | "EMPLOYEE";
export type AccountKind = "STUDENT" | "STAFF" | "OTHER";

export interface Settings {
	reset_needs_approval: boolean;
	foundation_can_view: boolean;
	claims_enabled: boolean;
	auto_suspend: boolean;
	suspend_after_days: number;
	staff_domain: string | null;
	student_domain: string | null;
	staff_pattern: string;
	student_pattern: string;
	staff_org_unit: string | null;
	student_org_unit: string | null;
}

export interface Connection {
	id: string;
	owner: "OWN" | "FOUNDATION";
	admin_email: string | null;
	client_email: string | null;
	status: "ACTIVE" | "ERROR";
	last_error: string | null;
	checked_at: string;
	domains: string[];
	org_unit_path: string | null;
}

export interface Overview {
	connection: Connection | null;
	settings: Settings;
	details_visible: boolean;
	scopes: string[];
	counts: {
		accounts: number;
		suspended: number;
		groups: number;
		pending_requests: number;
	};
}

export interface Account {
	id: string;
	person_id: string | null;
	kind: AccountKind;
	email: string;
	full_name: string;
	org_unit_path: string;
	status: "ACTIVE" | "SUSPENDED";
	origin: string;
	password_issued: boolean;
	password_reset_at: string | null;
	departed_at: string | null;
	keep_active: boolean;
	created_at: string;
	number: string | null;
	unit: string | null;
}

export interface Candidate {
	person_id: string;
	full_name: string;
	number: string | null;
	unit: string | null;
	email: string | null;
}

export interface CandidateList {
	items: Candidate[];
	domain: string;
	pattern: string;
	org_unit_path: string;
}

export interface CreateResult {
	person_id: string;
	full_name: string;
	email: string;
	result: "CREATED" | "EXISTS" | "FAILED";
	message: string | null;
	temporary_password?: string;
}

export interface NewPassword {
	id: string;
	email: string;
	full_name: string;
	temporary_password: string;
}

export interface DirectoryEntry {
	google_user_id: string;
	email: string;
	full_name: string;
	org_unit_path: string;
	suspended: boolean;
	suggested_person_id: string | null;
	suggested_role: PersonRole | null;
	suggested_label: string | null;
}

export interface OrgUnit {
	name: string;
	path: string;
}

export interface Group {
	id: string;
	email: string;
	name: string;
	description: string | null;
}

export interface Member {
	id: string;
	email: string;
	full_name: string | null;
	role: string;
}

export interface AccountRequest {
	id: string;
	kind: "CLAIM" | "RESET";
	person_kind: AccountKind;
	full_name: string;
	email: string;
	status: "PENDING" | "APPROVED" | "REJECTED" | "CANCELLED" | "DONE";
	note: string | null;
	decided_at: string | null;
	created_at: string;
}

export interface InstitutionRow {
	institution_id: string;
	name: string;
	has_own_workspace: boolean;
	shared_domain: string | null;
	shared_org_unit_path: string | null;
	accounts: number;
	suspended: number;
	pending_requests: number;
	details_visible: boolean;
}

export interface OwnAccount {
	id: string;
	email: string;
	status: "ACTIVE" | "SUSPENDED";
	password_issued: boolean;
	password_reset_at: string | null;
	reset: "READY" | "WAITING" | "ASK" | "BLOCKED";
}

export interface OwnAccounts {
	connected: boolean;
	listed: boolean;
	claim?: { domain: string; suggestion: string | null } | null;
	sso_provider?: string | null;
	accounts: OwnAccount[];
	requests: AccountRequest[];
}

const BASE = "/google_workspace";
/** What the server takes in one call. */
export const CREATE_BATCH = 20;
export const LINK_BATCH = 50;
export const MEMBER_BATCH = 50;

export function gws(client: EdutrenClient) {
	const get = async <T>(path: string, query: Record<string, string> = {}) =>
		(
			await client.apiList<{ data: T }>(
				path,
				new URLSearchParams(
					Object.entries(query).filter(([, value]) => value !== ""),
				).toString(),
			)
		).data;
	const send = async <T>(method: string, path: string, body?: unknown) =>
		(
			await client.apiWrite<T>(path, {
				method,
				...(body === undefined ? {} : { body: JSON.stringify(body) }),
			})
		).data;
	return {
		overview: () => get<Overview>(`${BASE}/overview`),
		connect: (body: {
			admin_email: string;
			private_key_json: string;
			replace?: boolean;
		}) => send<{ domains: string[] }>("PUT", `${BASE}/connection`, body),
		check: () => send("POST", `${BASE}/connection/check`),
		disconnect: () =>
			send<{ unlinked_accounts: number }>("DELETE", `${BASE}/connection`),
		saveSettings: (body: Settings) => send("PUT", `${BASE}/settings`, body),

		accounts: (query: Record<string, string>) =>
			client.apiList<{
				data: Account[];
				meta: { next_cursor?: string | null; total?: number | null };
			}>(
				`${BASE}/accounts`,
				new URLSearchParams(
					Object.entries(query).filter(([, value]) => value !== ""),
				).toString(),
			),
		candidates: (query: Record<string, string>) =>
			get<CandidateList>(`${BASE}/candidates`, query),
		create: (body: {
			role: PersonRole;
			org_unit_path: string;
			items: { person_id: string; email: string }[];
		}) => send<CreateResult[]>("POST", `${BASE}/accounts`, body),
		directory: (query: Record<string, string>) =>
			get<{ items: DirectoryEntry[]; next_page: string | null }>(
				`${BASE}/directory`,
				query,
			),
		link: (
			items: {
				google_user_id: string;
				person_id?: string | null;
				role?: PersonRole | null;
			}[],
		) =>
			send<{
				linked: number;
				failed: { google_user_id: string; message: string }[];
			}>("POST", `${BASE}/accounts/link`, { items }),
		move: (id: string, org_unit_path: string) =>
			send("PATCH", `${BASE}/accounts/${id}`, { org_unit_path }),
		unlink: (id: string) => send("DELETE", `${BASE}/accounts/${id}`),
		reset: (id: string) =>
			send<NewPassword>("POST", `${BASE}/accounts/${id}/reset`),
		suspend: (id: string) => send("POST", `${BASE}/accounts/${id}/suspend`),
		restore: (id: string) => send("POST", `${BASE}/accounts/${id}/restore`),

		orgUnits: () => get<OrgUnit[]>(`${BASE}/org-units`),
		createOrgUnit: (name: string, parent_path: string) =>
			send<OrgUnit>("POST", `${BASE}/org-units`, { name, parent_path }),
		groups: () => get<Group[]>(`${BASE}/groups`),
		createGroup: (body: {
			name: string;
			email: string;
			description?: string;
		}) => send<Group>("POST", `${BASE}/groups`, body),
		linkGroup: (email: string) =>
			send<Group>("POST", `${BASE}/groups/link`, { email }),
		removeGroup: (id: string, delete_at_google: boolean) =>
			send("POST", `${BASE}/groups/${id}/remove`, { delete_at_google }),
		members: (id: string) => get<Member[]>(`${BASE}/groups/${id}/members`),
		addMembers: (id: string, account_ids: string[]) =>
			send<{ added: number; failed: { email: string; message: string }[] }>(
				"POST",
				`${BASE}/groups/${id}/members`,
				{ account_ids },
			),
		removeMember: (id: string, member: string) =>
			send(
				"DELETE",
				`${BASE}/groups/${id}/members/${encodeURIComponent(member)}`,
			),

		requests: (all: boolean) =>
			get<AccountRequest[]>(`${BASE}/requests`, { show: all ? "all" : "" }),
		approve: (id: string, body: { email?: string; org_unit_path?: string }) =>
			send("POST", `${BASE}/requests/${id}/approve`, body),
		reject: (id: string, note: string) =>
			send("POST", `${BASE}/requests/${id}/reject`, {
				note: note.trim() || null,
			}),

		institutions: () => get<InstitutionRow[]>(`${BASE}/institutions`),
		institutionAccounts: (id: string) =>
			get<Account[]>(`${BASE}/institutions/${id}/accounts`),
		share: (id: string, domain: string, org_unit_path: string) =>
			send("PUT", `${BASE}/institutions/${id}/share`, {
				domain,
				org_unit_path,
			}),
		stopSharing: (id: string) =>
			send("DELETE", `${BASE}/institutions/${id}/share`),

		own: () => get<OwnAccounts>(`/portal${BASE}/accounts`),
		resetOwn: (id: string, password: string) =>
			send<{ status: "DONE" | "WAITING"; temporary_password?: string }>(
				"POST",
				`/portal${BASE}/accounts/${id}/reset`,
				{ password },
			),
		claim: (email: string) =>
			send<AccountRequest>("POST", `/portal${BASE}/claims`, { email }),
		cancelRequest: (id: string) =>
			send("POST", `/portal${BASE}/requests/${id}/cancel`),
	};
}

export type GoogleWorkspaceApi = ReturnType<typeof gws>;

export const KIND_LABEL: Record<AccountKind, string> = {
	STUDENT: "Siswa",
	STAFF: "Pegawai",
	OTHER: "Alamat bersama",
};

export const STATUS_LABEL: Record<Account["status"], string> = {
	ACTIVE: "Aktif",
	SUSPENDED: "Ditangguhkan",
};

export const STATUS_TONE: Record<Account["status"], Tone> = {
	ACTIVE: "success",
	SUSPENDED: "warning",
};

export const REQUEST_LABEL: Record<AccountRequest["status"], string> = {
	PENDING: "Menunggu admin",
	APPROVED: "Disetujui",
	REJECTED: "Ditolak",
	CANCELLED: "Dibatalkan",
	DONE: "Selesai",
};

export const REQUEST_TONE: Record<AccountRequest["status"], Tone> = {
	PENDING: "warning",
	APPROVED: "success",
	REJECTED: "danger",
	CANCELLED: "neutral",
	DONE: "success",
};

export function errorCode(error: unknown): string | undefined {
	return (error as { body?: { code?: string } } | null)?.body?.code;
}

export function errorText(error: unknown, fallback: string): string {
	return error instanceof Error && error.message ? error.message : fallback;
}

export function chunks<T>(items: readonly T[], size: number): T[][] {
	const out: T[][] = [];
	for (let i = 0; i < items.length; i += size) out.push(items.slice(i, i + size));
	return out;
}

export interface PasswordRow {
	full_name: string;
	email: string;
	unit?: string | null;
	password: string;
}

/** A cell that a spreadsheet neither splits nor runs as a formula. */
function cell(value: string): string {
	const safe = /^[=+\-@\t\r]/.test(value) ? `'${value}` : value;
	return `"${safe.replaceAll('"', '""')}"`;
}

/** Temporary passwords as a list to hand out; the only copy there will be. */
export function passwordCsv(rows: readonly PasswordRow[]): string {
	return [
		["Nama", "Kelas atau jabatan", "Email", "Kata sandi sementara"],
		...rows.map((r) => [r.full_name, r.unit ?? "", r.email, r.password]),
	]
		.map((row) => row.map(cell).join(","))
		.join("\r\n");
}

/** Units under one another, so a list reads like the tree at Google. */
export function unitChoices(units: readonly OrgUnit[], root: string): string[] {
	return [...new Set([root, ...units.map((unit) => unit.path)])].sort((a, b) =>
		a.localeCompare(b, "id"),
	);
}

export const unitName = (path: string): string =>
	path === "/" ? "/ (unit utama)" : path;

/** The email of the service account in a key file, or what is wrong with the file. */
export function readKeyFile(
	text: string,
): { client_email: string } | { problem: string } {
	try {
		const key = JSON.parse(text) as Record<string, unknown>;
		if (
			key.type === "service_account" &&
			typeof key.client_email === "string" &&
			typeof key.private_key === "string"
		)
			return { client_email: key.client_email };
	} catch {
		// Not JSON at all: the same advice applies.
	}
	return {
		problem:
			"Ini bukan berkas kunci service account. Unduh kunci berformat JSON dari Google Cloud.",
	};
}

/** The number Google Admin asks for next to the scopes. */
export function clientIdOf(text: string): string | null {
	try {
		const id = (JSON.parse(text) as { client_id?: unknown }).client_id;
		return typeof id === "string" ? id : null;
	} catch {
		return null;
	}
}

/** What the reset button of an own account does next. */
export const OWN_RESET_LABEL: Record<OwnAccount["reset"], string | null> = {
	READY: "Atur ulang kata sandi",
	ASK: "Ajukan atur ulang kata sandi",
	WAITING: null,
	BLOCKED: null,
};
