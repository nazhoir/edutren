// Registri modul UI: gabungan metadata kode (schema.generated) + konfigurasi tampilan.
import type { InstitutionCategory } from "@edutren/i18n-terms";
import { CATEGORY_LABELS } from "../shared/core/labels";
import type { ModuleMeta } from "../shared/core/types";
import { childTables, MODULE_META, SCHEMA } from "../shared/schema/schema";
import { MODULE_ICONS } from "../shared/ui/moduleIcons.generated";
import { COURSE_MODULES } from "./courses/views";
import { EDUCATION_MODULES } from "./education/views";
import { EVOTE_MODULES } from "./evote/views";
import { FACET_MODULES } from "./facets";
import { FINANCE_MODULES } from "./finance/views";
import { GOVERNANCE_MODULES } from "./governance/views";
import { HIGHER_MODULES } from "./higher/views";
import { HR_MODULES } from "./hr/views";
import { OPERATIONS_MODULES } from "./operations/views";
import { SERVICE_MODULES } from "./services/views";
import type { ChildConfig, ModuleUi, ViewConfig } from "./types";
import { WEB_MODULES } from "./web/views";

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

export function viewHref(code: string, key: string): string {
	return `/modules/${code}/${key}`;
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
