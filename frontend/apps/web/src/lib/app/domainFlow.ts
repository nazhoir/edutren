// Alur pengaturan domain bertahap: (1) pola alamat, (2) label subdomain per
// modul/grup, (3) alamat tambahan opsional. Murni agar dapat diuji `bun test`
// tanpa merender komponen.
import { updateDomainSchema } from "@edutren/schemas";

export type DomainMode = "SINGLE" | "SUBDOMAIN";
export type DomainStep = 1 | 2 | 3;

export interface DomainModule {
	code: string;
	name: string;
}

export interface DomainGroup {
	code: string;
	label: string;
}

export interface DomainDraft {
	mode: DomainMode;
	domain: string;
	moduleLabels: Record<string, string>;
	groupLabels: Record<string, string>;
	enabledModules: readonly DomainModule[];
	installedGroups: readonly DomainGroup[];
}

export interface PatternHost {
	hostname: string;
	targetType: "WORKSPACE" | "MODULE" | "GROUP";
	targetCode: string | null;
	target: string;
}

export const DOMAIN_STEPS = [
	{
		number: 1,
		label: "Pola alamat",
		hint: "Satu alamat atau alamat per modul",
	},
	{ number: 2, label: "Label subdomain", hint: "Alamat tiap modul dan grup" },
	{ number: 3, label: "Alamat tambahan", hint: "Opsional, domain lain" },
] as const;

function label(draft: DomainDraft, code: string): string {
	return (draft.moduleLabels[code] ?? "").trim();
}

function groupLabel(draft: DomainDraft, code: string): string {
	return (draft.groupLabels[code] ?? "").trim();
}

/** Muatan `PUT /api/v1/domains`: pola + label saja, tanpa binding kustom. */
export function domainPayload(draft: DomainDraft) {
	const base = draft.domain.trim();
	if (draft.mode === "SINGLE") {
		return { mode: draft.mode, domain: base, modules: [], groups: [] };
	}
	return {
		mode: draft.mode,
		domain: base,
		modules: draft.enabledModules
			.map((item) => ({
				module_code: item.code,
				subdomain: label(draft, item.code),
			}))
			.filter((entry) => entry.subdomain),
		groups: draft.installedGroups
			.map((group) => ({
				group_code: group.code,
				subdomain: groupLabel(draft, group.code),
			}))
			.filter((entry) => entry.subdomain),
	};
}

/**
 * Hostname yang dibentuk oleh pola. Domain dasar selalu ada; label kosong
 * berarti modul/grup memakai domain dasar (tidak dibuatkan host sendiri).
 */
export function patternHosts(draft: DomainDraft): PatternHost[] {
	const base = draft.domain.trim();
	if (!base) return [];
	const hosts: PatternHost[] = [
		{
			hostname: base,
			targetType: "WORKSPACE",
			targetCode: null,
			target: "Semua modul",
		},
	];
	if (draft.mode === "SINGLE") return hosts;
	for (const item of draft.enabledModules) {
		const sub = label(draft, item.code);
		if (sub) {
			hosts.push({
				hostname: `${sub}.${base}`,
				targetType: "MODULE",
				targetCode: item.code,
				target: item.name,
			});
		}
	}
	for (const group of draft.installedGroups) {
		const sub = groupLabel(draft, group.code);
		if (sub) {
			hosts.push({
				hostname: `${sub}.${base}`,
				targetType: "GROUP",
				targetCode: group.code,
				target: `Grup ${group.label}`,
			});
		}
	}
	return hosts;
}

/** Masalah yang menghalangi maju dari langkah `target` (1 atau 2). */
export function stepProblem(
	draft: DomainDraft,
	target: DomainStep,
): string | null {
	if (target >= 3) return null;
	if (target === 1) {
		const parsed = updateDomainSchema.safeParse({
			mode: draft.mode,
			domain: draft.domain,
		});
		return parsed.success
			? null
			: (parsed.error.issues[0]?.message ?? "Domain tidak valid.");
	}
	if (draft.mode === "SUBDOMAIN" && draft.enabledModules.length === 0) {
		return "Aktifkan minimal satu modul sebelum memakai alamat per modul.";
	}
	const parsed = updateDomainSchema.safeParse(domainPayload(draft));
	return parsed.success
		? null
		: (parsed.error.issues[0]?.message ?? "Input domain tidak valid.");
}

/**
 * Hostname kustom harus nama domain penuh dan belum dipakai binding lain.
 * `existing` dibandingkan tanpa memperhatikan huruf besar/kecil.
 */
export function customHostnameProblem(
	raw: string,
	existing: readonly string[],
): string | null {
	const hostname = raw.trim().toLowerCase();
	if (!hostname)
		return "Tulis hostname kustom lebih dulu, mis. erp.sekolahku.com.";
	if (
		!/^(?=.{1,253}$)([a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?\.)+[a-z]{2,}$/.test(
			hostname,
		)
	) {
		return "Hostname harus nama domain penuh tanpa http://, mis. erp.sekolahku.com.";
	}
	if (existing.some((item) => item.trim().toLowerCase() === hostname)) {
		return "Hostname sudah terdaftar di ruang kerja ini.";
	}
	return null;
}
