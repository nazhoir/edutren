// Peran kustom, pengaturan akses semua peran (bawaan & kustom), dan kebijakan persetujuan CRUD.
// target: backend belum punya tabel/endpoint peran kustom, override izin, dan kebijakan CRUD.
import type { Permission } from "./types";

export interface CustomRole {
	code: string;
	label: string;
	description: string;
	grants: Permission[];
	/** Lembaga pemilik peran; `all` = berlaku untuk semua lembaga. */
	unit_id: string;
}

export type FeatureAction = "view" | "create" | "edit" | "delete";

export const FEATURE_ACTIONS: { key: FeatureAction; label: string }[] = [
	{ key: "view", label: "Lihat" },
	{ key: "create", label: "Tambah" },
	{ key: "edit", label: "Ubah" },
	{ key: "delete", label: "Hapus" },
];

/** Override untuk peran mana pun, termasuk peran bawaan. */
export interface RoleAccess {
	code: string;
	/** Bila ada, menggantikan grants bawaan peran. */
	grants?: Permission[];
	/** Kunci `modul/tampilan` → aksi yang diizinkan; ketiadaan = turunan izin. */
	features?: Record<string, FeatureAction[]>;
}

/** Kebijakan persetujuan untuk CRUD sebuah fitur. */
export interface ApprovalPolicy {
	/** `*` = semua fitur; selain itu `modul/tampilan`. */
	feature: string;
	actions: FeatureAction[];
	/** Peran penyetuju berurutan (berjenjang). */
	steps: string[];
}

const STORAGE_KEY = "postren-demo-custom-roles";
const ACCESS_KEY = "postren-demo-role-access";
const POLICY_KEY = "postren-demo-approval-policies";

const SEED: CustomRole[] = [
	{ code: "WAKA_KURIKULUM", label: "Wakil Kepala Kurikulum", description: "Menyusun kurikulum, pembagian tugas mengajar, dan jadwal ujian lembaga.", grants: ["ACADEMIC_READ", "ACADEMIC_WRITE", "SELF_SERVICE"], unit_id: "unit-sma" },
	{ code: "BENDAHARA_PONDOK", label: "Bendahara Pondok", description: "Syahriah, uang saku santri, dan kas pondok.", grants: ["FINANCE_READ", "FINANCE_WRITE", "SELF_SERVICE"], unit_id: "unit-ponpes" },
];

/** Contoh kebijakan: semua CRUD oleh peran tanpa APPROVE diajukan ke Kepala Sekolah;
 *  data peserta didik melewati dua langkah (Kepala Sekolah lalu Admin Yayasan). */
const SEED_POLICIES: ApprovalPolicy[] = [
	{ feature: "*", actions: ["create", "edit", "delete"], steps: ["PRINCIPAL"] },
	{ feature: "students/siswa", actions: ["create", "edit", "delete"], steps: ["PRINCIPAL", "FOUNDATION_ADMIN"] },
];

let rows = $state<CustomRole[]>([...SEED]);
let access = $state<RoleAccess[]>([]);
let policies = $state<ApprovalPolicy[]>([...SEED_POLICIES]);

export function customRoles(): CustomRole[] {
	return rows;
}

export function customRole(code: string): CustomRole | undefined {
	return rows.find((r) => r.code === code);
}

export function saveCustomRole(role: CustomRole): void {
	rows = rows.some((r) => r.code === role.code) ? rows.map((r) => (r.code === role.code ? role : r)) : [role, ...rows];
	persist();
}

export function deleteCustomRole(code: string): void {
	rows = rows.filter((r) => r.code !== code);
	persist();
}

export function roleAccess(code: string): RoleAccess | undefined {
	return access.find((r) => r.code === code);
}

export function saveRoleGrants(code: string, grants: Permission[]): void {
	upsertAccess(code, { grants });
}

export function saveRoleFeature(code: string, feature: string, actions: FeatureAction[]): void {
	const current = roleAccess(code);
	upsertAccess(code, { features: { ...(current?.features ?? {}), [feature]: actions } });
}

export function resetRoleAccess(code: string): void {
	access = access.filter((r) => r.code !== code);
	persistAccess();
}

export function approvalPolicies(): ApprovalPolicy[] {
	return policies;
}

/** Kebijakan paling spesifik; `*` dipakai bila fitur tidak punya kebijakan sendiri. */
export function approvalPolicy(feature: string): ApprovalPolicy | undefined {
	return policies.find((p) => p.feature === feature) ?? policies.find((p) => p.feature === "*");
}

export function saveApprovalPolicy(policy: ApprovalPolicy): void {
	policies = policies.some((p) => p.feature === policy.feature) ? policies.map((p) => (p.feature === policy.feature ? policy : p)) : [policy, ...policies];
	persistPolicies();
}

export function deleteApprovalPolicy(feature: string): void {
	policies = policies.filter((p) => p.feature !== feature);
	persistPolicies();
}

/** Kembalikan ke contoh bawaan (tombol "Reset data" di panel demo). */
export function resetCustomRoles(): void {
	rows = [...SEED];
	access = [];
	policies = [...SEED_POLICIES];
	persist();
	persistAccess();
	persistPolicies();
}

export function restoreCustomRoles(): void {
	try {
		const raw = window.localStorage.getItem(STORAGE_KEY);
		if (raw) {
			const saved: unknown = JSON.parse(raw);
			if (Array.isArray(saved)) rows = saved.filter(isCustomRole);
		}
		const savedAccess: unknown = JSON.parse(window.localStorage.getItem(ACCESS_KEY) ?? "null");
		if (Array.isArray(savedAccess)) access = savedAccess.filter(isRoleAccess);
		const savedPolicies: unknown = JSON.parse(window.localStorage.getItem(POLICY_KEY) ?? "null");
		if (Array.isArray(savedPolicies)) policies = savedPolicies.filter(isPolicy);
	} catch {
		// localStorage rusak/tidak tersedia: pakai contoh bawaan.
	}
}

function upsertAccess(code: string, patch: Omit<RoleAccess, "code">): void {
	const current = roleAccess(code);
	const next: RoleAccess = { code, ...current, ...patch };
	access = current ? access.map((r) => (r.code === code ? next : r)) : [...access, next];
	persistAccess();
}

function isCustomRole(value: unknown): value is CustomRole {
	const row = value as Partial<CustomRole> | null;
	return !!row && typeof row.code === "string" && typeof row.label === "string" && typeof row.unit_id === "string" && Array.isArray(row.grants);
}

function isRoleAccess(value: unknown): value is RoleAccess {
	const row = value as Partial<RoleAccess> | null;
	return !!row && typeof row.code === "string" && (!row.grants || Array.isArray(row.grants)) && (!row.features || typeof row.features === "object");
}

function isPolicy(value: unknown): value is ApprovalPolicy {
	const row = value as Partial<ApprovalPolicy> | null;
	return !!row && typeof row.feature === "string" && Array.isArray(row.actions) && Array.isArray(row.steps);
}

function persist(): void {
	try {
		window.localStorage.setItem(STORAGE_KEY, JSON.stringify(rows));
	} catch {
		// abaikan
	}
}

function persistAccess(): void {
	try {
		window.localStorage.setItem(ACCESS_KEY, JSON.stringify(access));
	} catch {
		// abaikan
	}
}

function persistPolicies(): void {
	try {
		window.localStorage.setItem(POLICY_KEY, JSON.stringify(policies));
	} catch {
		// abaikan
	}
}
