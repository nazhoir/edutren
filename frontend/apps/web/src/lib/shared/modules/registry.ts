// Registri modul UI: gabungan metadata kode (schema.generated) + konfigurasi tampilan.
import type { InstitutionCategory } from "@edutren/i18n-terms";
import { CATEGORY_LABELS } from "../core/labels";
import type { ModuleMeta } from "../core/types";
import { childTables, MODULE_META, SCHEMA } from "../schema/schema";
import { MODULE_ICONS } from "../ui/moduleIcons.generated";
import { COURSE_MODULES } from "./courses";
import { EDUCATION_MODULES } from "./education";
import { EVOTE_MODULES } from "./evote";
import { FACET_MODULES } from "./facets";
import { FINANCE_MODULES } from "./finance";
import { GOVERNANCE_MODULES } from "./governance";
import { HIGHER_MODULES } from "./higher";
import { HR_MODULES } from "./hr";
import { OPERATIONS_MODULES } from "./operations";
import { SERVICE_MODULES } from "./services";
import type { ChildConfig, ModuleUi, ViewConfig } from "./types";
import { WEB_MODULES } from "./web";

export type RegisteredModule = ModuleUi & {
	meta: ModuleMeta & { target?: boolean };
	categoryLabel: string;
};

const CONFIGS: ModuleUi[] = [
	...FINANCE_MODULES,
	...OPERATIONS_MODULES,
	...HR_MODULES,
	...GOVERNANCE_MODULES,
	...WEB_MODULES,
	...EDUCATION_MODULES,
	...EVOTE_MODULES,
	...HIGHER_MODULES,
	...COURSE_MODULES,
	...FACET_MODULES,
	...SERVICE_MODULES,
];

export const MODULES: RegisteredModule[] = MODULE_META.map((meta) => {
	const ui = CONFIGS.find((c) => c.code === meta.code);
	if (!ui) throw new Error(`Modul ${meta.code} belum punya konfigurasi UI`);
	return {
		...ui,
		// Edutren module icon set (green line + gold accent) when one exists.
		icon: MODULE_ICONS[meta.code] ? `mod:${meta.code}` : ui.icon,
		// Facet screens still use the parent module for data and feature access.
		views: ui.views.map((view) => ({
			...view,
			module: view.dataModule ?? meta.code,
		})),
		meta,
		categoryLabel: CATEGORY_LABELS[meta.category] ?? meta.category,
	};
}).sort((a, b) => {
	const tierA = a.meta.tier === "core" ? 0 : 1;
	const tierB = b.meta.tier === "core" ? 0 : 1;
	return (
		tierA - tierB ||
		a.meta.categoryRank - b.meta.categoryRank ||
		a.label.localeCompare(b.label, "id")
	);
});

const BY_CODE = new Map(MODULES.map((m) => [m.code, m]));

export function moduleByCode(code: string): RegisteredModule | undefined {
	return BY_CODE.get(code);
}

export function viewOf(code: string, key: string): ViewConfig | undefined {
	return BY_CODE.get(code)?.views.find((v) => v.key === key);
}

/** The main generic view for a table (the target of reference links). */
export function viewForTable(
	table: string,
): { module: RegisteredModule; view: ViewConfig } | undefined {
	let fallback: { module: RegisteredModule; view: ViewConfig } | undefined;
	for (const module of MODULES) {
		for (const view of module.views) {
			if (view.table !== table || view.custom) continue;
			if (!view.hidden) return { module, view };
			fallback ??= { module, view };
		}
	}
	return fallback;
}

export function detailHref(table: string, id: unknown): string | null {
	if (id === null || id === undefined || id === "") return null;
	const target = viewForTable(table);
	return target
		? `/modules/${target.module.code}/${target.view.key}/${String(id)}`
		: null;
}

export function viewHref(code: string, key: string): string {
	return `/modules/${code}/${key}`;
}

/** Child tabs in the detail: explicit from the configuration or derived from FKs. */
export function childrenOf(view: ViewConfig): ChildConfig[] {
	if (view.children === false) return [];
	if (view.children) return view.children;
	return childTables(view.table)
		.filter(({ table }) => SCHEMA[table]?.module === SCHEMA[view.table]?.module)
		.map(({ table, fk }) => ({
			table,
			fk,
			label: viewForTable(table)?.view.label ?? table,
		}));
}

/** Menu groups per category for the admin sidebar. */
export function modulesByCategory(
	active: ReadonlySet<string>,
): { tier: string; category: string; modules: RegisteredModule[] }[] {
	const groups: {
		tier: string;
		category: string;
		modules: RegisteredModule[];
	}[] = [];
	for (const module of MODULES) {
		if (!active.has(module.code)) continue;
		const tier = module.meta.tier === "core" ? "Modul inti" : "Plugin";
		let group = groups.find(
			(g) => g.tier === tier && g.category === module.categoryLabel,
		);
		if (!group) {
			group = { tier, category: module.categoryLabel, modules: [] };
			groups.push(group);
		}
		group.modules.push(module);
	}
	return groups;
}

export const ALL_MODULE_CODES = MODULES.map((m) => m.code);

/** Transitive prerequisites (informational) — all modules may be installed (owner decision 2026-12-11). */
export function prerequisites(code: string): string[] {
	const seen = new Set<string>();
	const walk = (c: string) => {
		for (const dep of BY_CODE.get(c)?.meta.dependsOn ?? []) {
			if (seen.has(dep)) continue;
			seen.add(dep);
			walk(dep);
		}
	};
	walk(code);
	return [...seen];
}

export function dependents(code: string): string[] {
	return MODULES.filter((m) => m.meta.dependsOn.includes(code)).map(
		(m) => m.code,
	);
}
