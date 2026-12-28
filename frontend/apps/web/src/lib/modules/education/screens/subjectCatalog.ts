// Types and filtering of the national subject catalog (`/api/v1/academic/subject-catalog`).

export interface CatalogItem {
	key: string;
	framework: "MERDEKA" | "K13";
	stage: string;
	code: string;
	name: string;
	cluster: string;
	group: string;
	phases: string[];
	grade_hours: Record<string, number>;
	weekly_hours: number;
	source: string;
	note?: string;
	/** The subject already created from this entry in this workspace. */
	subject_id: string | null;
}

export interface InstitutionOption {
	id: string;
	name: string;
	category: string;
}

export interface DistributedSubject {
	id: string;
	code: string;
	name: string;
	framework_type: string | null;
	stage: string | null;
	cluster: string | null;
	subject_group: string | null;
	phases: string | null;
	weekly_hours: number;
	shown_in: "ALL" | "SELECTED";
	institution_ids: string[];
}

export interface Distribution {
	institutions: InstitutionOption[];
	subjects: DistributedSubject[];
}

export interface AdoptResult {
	created: number;
	updated: number;
	skipped: { key: string; code: string; name: string }[];
}

export interface CatalogFilter {
	framework: string;
	stage: string;
	phase: string;
	cluster: string;
	group: string;
	search: string;
}

export const FRAMEWORK_LABEL: Record<string, string> = {
	MERDEKA: "Kurikulum Merdeka",
	K13: "Kurikulum 2013",
	CUSTOM: "Kurikulum sendiri",
};

export const STAGE_LABEL: Record<string, string> = {
	PAUD: "PAUD/RA",
	SD: "SD/MI",
	SMP: "SMP/MTs",
	SMA: "SMA/MA",
	SMK: "SMK/MAK",
};

export function matches(item: CatalogItem, f: CatalogFilter): boolean {
	const q = f.search.trim().toLowerCase();
	return (
		(!f.framework || item.framework === f.framework) &&
		(!f.stage || item.stage === f.stage) &&
		(!f.phase || item.phases.includes(f.phase)) &&
		(!f.cluster || item.cluster === f.cluster) &&
		(!f.group || item.group === f.group) &&
		(!q ||
			item.name.toLowerCase().includes(q) ||
			item.code.toLowerCase().includes(q))
	);
}

/** "3 JP" when every grade has the same hours, otherwise "2 sampai 4 JP". */
export function hoursText(hours: Record<string, number>): string {
	const values = Object.values(hours);
	if (values.length === 0) return "";
	const id = (n: number) => String(n).replace(".", ",");
	const low = Math.min(...values);
	const high = Math.max(...values);
	return low === high
		? `${id(low)} JP per minggu`
		: `${id(low)} sampai ${id(high)} JP per minggu`;
}

export function groupByCluster(
	items: CatalogItem[],
): { cluster: string; items: CatalogItem[] }[] {
	const groups = new Map<string, CatalogItem[]>();
	for (const item of items) {
		const list = groups.get(item.cluster);
		if (list) list.push(item);
		else groups.set(item.cluster, [item]);
	}
	return [...groups]
		.map(([cluster, list]) => ({ cluster, items: list }))
		.sort((a, b) => a.cluster.localeCompare(b.cluster, "id"));
}

/** Distinct values of one field, for a filter that only offers what exists. */
export function choices(
	items: CatalogItem[],
	pick: (item: CatalogItem) => string | string[],
): string[] {
	return [...new Set(items.flatMap(pick))].sort((a, b) =>
		a.localeCompare(b, "id"),
	);
}

export function adoptMessage(result: AdoptResult): string {
	const parts: string[] = [];
	if (result.created > 0) parts.push(`${result.created} mapel ditambahkan.`);
	if (result.updated > 0) {
		parts.push(`${result.updated} mapel yang sudah ada diperbarui.`);
	}
	if (result.skipped.length > 0) {
		parts.push(
			`Dilewati karena kodenya sudah dipakai mapel lain: ${result.skipped
				.map((s) => `${s.name} (${s.code})`)
				.join(", ")}.`,
		);
	}
	return parts.join(" ");
}
