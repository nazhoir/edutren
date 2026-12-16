// Penyimpanan data demo di memori. Larik tabel tidak reaktif (cepat); `revision` reaktif
// dinaikkan setiap perubahan sehingga query yang membacanya ikut diperbarui.
import { DEMO_TODAY } from "../core/format";
import type { Row } from "../core/types";
import { demo } from "../state/demo.svelte";
import { type PersonaIds, seed, type Tables } from "./seed";

/**
 * Persona aktif: id siswa/guru/periode mengikuti pilihan di panel demo dan switch lembaga,
 * sehingga semua halaman portal otomatis memakai baris lembaga yang aktif.
 */
function activePersona(base: PersonaIds): PersonaIds {
	const out = { ...base };
	Object.defineProperties(out, {
		studentId: { enumerable: true, get: () => base.studentIds[`${demo.persona}:${demo.activeUnitFor("siswa")}`] ?? base.studentId },
		studentUserId: { enumerable: true, get: () => base.studentUserIds[demo.persona] || base.studentUserId },
		teacherEmployeeId: { enumerable: true, get: () => base.teacherEmployeeIds[demo.activeUnitFor("guru")] ?? base.teacherEmployeeId },
		homeroomGroupId: { enumerable: true, get: () => (demo.area === "guru" ? (base.homeroomGroupIds[demo.activeUnitFor("guru")] ?? "") : base.homeroomGroupId) },
		activePeriodId: { enumerable: true, get: () => base.periodIds[demo.activeUnitId] ?? base.activePeriodId },
	});
	return out;
}

let idCounter = 0;

class DemoDb {
	revision = $state(0);
	tables: Tables;
	persona: PersonaIds;
	private index: Record<string, Map<string, Row>> = {};

	constructor() {
		const seeded = seed();
		this.tables = seeded.tables;
		this.persona = activePersona(seeded.persona);
		this.reindex();
	}

	private reindex(): void {
		this.index = {};
		for (const [name, rows] of Object.entries(this.tables)) {
			const map = new Map<string, Row>();
			for (const row of rows) map.set(row.id, row);
			this.index[name] = map;
		}
	}

	/** Baca semua baris (ikut melacak `revision`). */
	all(table: string): Row[] {
		void this.revision;
		return this.tables[table] ?? [];
	}

	get(table: string, id: unknown): Row | undefined {
		void this.revision;
		if (id === null || id === undefined) return undefined;
		return this.index[table]?.get(String(id));
	}

	/** Cari baris berdasarkan id di beberapa tabel (mis. pemilik dompet siswa/pegawai). */
	find(id: unknown, tables: string[]): { table: string; row: Row } | undefined {
		for (const table of tables) {
			const row = this.get(table, id);
			if (row) return { table, row };
		}
		return undefined;
	}

	where(table: string, predicate: (row: Row) => boolean): Row[] {
		return this.all(table).filter(predicate);
	}

	first(table: string, predicate: (row: Row) => boolean): Row | undefined {
		return this.all(table).find(predicate);
	}

	newId(): string {
		idCounter++;
		const tail = (DEMO_TODAY.getTime() + idCounter).toString(16).padStart(12, "0").slice(-12);
		return `0193f7a0-${String(idCounter).padStart(4, "0")}-7000-8000-${tail}`;
	}

	insert(table: string, values: Record<string, unknown>): Row {
		const row: Row = { ...values, id: (values.id as string | undefined) ?? this.newId() } as Row;
		if (!("created_at" in row)) row.created_at = new Date().toISOString();
		if (!this.tables[table]) this.tables[table] = [];
		(this.tables[table] as Row[]).unshift(row);
		if (!this.index[table]) this.index[table] = new Map();
		this.index[table]?.set(row.id, row);
		this.revision++;
		return row;
	}

	update(table: string, id: string, patch: Record<string, unknown>): Row | undefined {
		const row = this.index[table]?.get(id);
		if (!row) return undefined;
		Object.assign(row, patch);
		if ("updated_at" in row) row.updated_at = new Date().toISOString();
		this.revision++;
		return row;
	}

	remove(table: string, id: string): boolean {
		const rows = this.tables[table];
		if (!rows) return false;
		const idx = rows.findIndex((r) => r.id === id);
		if (idx < 0) return false;
		rows.splice(idx, 1);
		this.index[table]?.delete(id);
		this.revision++;
		return true;
	}

	reset(): void {
		const seeded = seed();
		this.tables = seeded.tables;
		this.persona = activePersona(seeded.persona);
		this.reindex();
		this.revision++;
	}

	count(table: string, predicate?: (row: Row) => boolean): number {
		const rows = this.all(table);
		return predicate ? rows.filter(predicate).length : rows.length;
	}
}

export const db = new DemoDb();
