// Skema gabungan UI demo: tabel database (dibangkitkan) + tabel inti + kolom/tabel target.
import { ENUM_LABELS, TONES } from "../core/labels";
import type { ColumnDef, ModuleMeta, TableDef } from "../core/types";
import { CORE_TABLES, EXTRA_ENUM_LABELS, STATUS_ENUMS, TARGET_COLUMNS, TARGET_TABLES, type ExtColumnDef } from "./schema.extra";
import { MODULE_META as GENERATED_MODULES, TABLES } from "./schema.generated";
import { REVISION_COLUMNS, REVISION_ENUM_LABELS, REVISION_TABLES, REVISION_TONES, TARGET_MODULES } from "./schema.targets";

export type SchemaColumn = ColumnDef & { target?: boolean };
export type SchemaTable = Omit<TableDef, "columns"> & { columns: SchemaColumn[]; target?: boolean };

Object.assign(ENUM_LABELS, EXTRA_ENUM_LABELS, REVISION_ENUM_LABELS);
Object.assign(TONES, {
	VERIFIED: "info",
	TESTED: "info",
	ENROLLED: "success",
	OVERDUE: "danger",
	VALIDATED: "success",
	SIGNED: "success",
	VOIDED: "danger",
	ENDED: "neutral",
	ACTION: "warning",
	WARNING: "danger",
	INFO: "info",
	ASSIGNED: "neutral",
	...REVISION_TONES,
});

function build(): Record<string, SchemaTable> {
	const out: Record<string, SchemaTable> = {};
	for (const table of [...Object.values(TABLES), ...Object.values(CORE_TABLES), ...Object.values(TARGET_TABLES), ...Object.values(REVISION_TABLES)]) {
		out[table.name] = { ...table, columns: table.columns.map((col) => ({ ...col })) };
	}
	for (const [name, cols] of [...Object.entries(TARGET_COLUMNS), ...Object.entries(REVISION_COLUMNS)]) {
		const table = out[name];
		if (!table) continue;
		for (const col of cols as ExtColumnDef[]) {
			if (!table.columns.some((existing) => existing.name === col.name)) table.columns.push({ ...col, target: col.target ?? true });
		}
	}
	for (const [name, spec] of Object.entries(STATUS_ENUMS)) {
		const col = out[name]?.columns.find((x) => x.name === spec.column);
		if (col && !col.enum) {
			col.enum = spec.values;
			col.kind = "enum";
		}
	}
	return out;
}

export const SCHEMA: Record<string, SchemaTable> = build();

/** Modul dari kode + modul target (ditandai `target`). */
export const MODULE_META: (ModuleMeta & { target?: boolean })[] = [...GENERATED_MODULES, ...TARGET_MODULES];

export function table(name: string): SchemaTable {
	const def = SCHEMA[name];
	if (!def) throw new Error(`Tabel tidak dikenal: ${name}`);
	return def;
}

export function column(tableName: string, name: string): SchemaColumn | undefined {
	return SCHEMA[tableName]?.columns.find((col) => col.name === name);
}

export function enumValues(tableName: string, name: string): string[] {
	return column(tableName, name)?.enum ?? [];
}

/** Tabel yang merujuk ke `target` (anak untuk tab detail). */
export function childTables(target: string): { table: string; fk: string }[] {
	const out: { table: string; fk: string }[] = [];
	for (const def of Object.values(SCHEMA)) {
		for (const col of def.columns) {
			if (col.ref === target && def.name !== target) out.push({ table: def.name, fk: col.name });
		}
	}
	return out;
}
