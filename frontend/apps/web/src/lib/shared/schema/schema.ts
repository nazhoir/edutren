// Skema gabungan UI: tabel database (dibangkitkan) + tabel inti + kolom/tabel tambahan.
import { ENUM_LABELS, TONES } from "../core/labels";
import type { ColumnDef, ModuleMeta, TableDef } from "../core/types";
import {
	CORE_TABLES,
	EXTRA_ENUM_LABELS,
	type ExtColumnDef,
	STATUS_ENUMS,
	TARGET_COLUMNS,
	TARGET_TABLES,
} from "./schema.extra";
import { MODULE_META as GENERATED_MODULES, TABLES } from "./schema.generated";
import {
	REVISION_COLUMNS,
	REVISION_ENUM_LABELS,
	REVISION_TABLES,
	REVISION_TONES,
	TARGET_MODULES,
} from "./schema.targets";

export type SchemaColumn = ColumnDef & { target?: boolean };
export type SchemaTable = Omit<TableDef, "columns"> & {
	columns: SchemaColumn[];
	target?: boolean;
};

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

/** A column without a CHECK is generated as plain text; its fixed choices are declared by hand. */
function adoptChoices(table: SchemaTable, declared: SchemaColumn) {
	const column = table.columns.find(({ name }) => name === declared.name);
	if (column?.kind !== "text" || column.enum || !declared.enum) return;
	column.kind = "enum";
	column.enum = declared.enum;
}

function build(): Record<string, SchemaTable> {
	const out: Record<string, SchemaTable> = {};
	for (const table of [
		...Object.values(TABLES),
		...Object.values(CORE_TABLES),
		...Object.values(TARGET_TABLES),
	]) {
		out[table.name] = {
			...table,
			columns: table.columns.map((col) => ({ ...col })),
		};
	}
	// Tabel revisi tidak boleh menimpa tabel yang sudah nyata di basis data:
	// seluruh kolomnya bertanda `target` (rencana), sehingga `liveColumns` akan
	// membuang semuanya dan layar tampil tanpa kolom. Kolom revisi yang belum ada
	// di skema nyata tetap ditambahkan (sebagai target), dan tabel yang belum
	// punya migrasi tetap dipakai apa adanya.
	for (const table of Object.values(REVISION_TABLES)) {
		const existing = out[table.name];
		if (!existing) {
			out[table.name] = {
				...table,
				columns: table.columns.map((col) => ({ ...col })),
			};
			continue;
		}
		const names = new Set(existing.columns.map((column) => column.name));
		for (const column of table.columns) {
			if (names.has(column.name)) adoptChoices(existing, column);
			else existing.columns.push({ ...column });
		}
	}
	for (const [name, cols] of [
		...Object.entries(TARGET_COLUMNS),
		...Object.entries(REVISION_COLUMNS),
	]) {
		const table = out[name];
		if (!table) continue;
		for (const col of cols as ExtColumnDef[]) {
			if (table.columns.some((existing) => existing.name === col.name))
				adoptChoices(table, col);
			else table.columns.push({ ...col, target: col.target ?? true });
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
// Satu kode hanya boleh muncul sekali: modul target adalah versi yang lebih baru
// dari entri generated, jadi entri terakhir menang. Duplikat dulu membuat
// `{#each ... (m.code)}` di `/apps` gagal (`each_key_duplicate`) saat katalog
// kosong, karena seluruh registri dirender tanpa penyaringan katalog server.
export const MODULE_META: (ModuleMeta & { target?: boolean })[] = [
	...new Map(
		[...GENERATED_MODULES, ...TARGET_MODULES].map(
			(meta) => [meta.code, meta] as const,
		),
	).values(),
];

export function table(name: string): SchemaTable {
	const def = SCHEMA[name];
	if (!def) throw new Error(`Tabel tidak dikenal: ${name}`);
	return def;
}

export function column(
	tableName: string,
	name: string,
): SchemaColumn | undefined {
	return SCHEMA[tableName]?.columns.find((col) => col.name === name);
}

/** Tabel yang merujuk ke `target` (anak untuk tab detail). */
export function childTables(target: string): { table: string; fk: string }[] {
	const out: { table: string; fk: string }[] = [];
	for (const def of Object.values(SCHEMA)) {
		for (const col of def.columns) {
			if (col.ref === target && def.name !== target)
				out.push({ table: def.name, fk: col.name });
		}
	}
	return out;
}
