// Penentu lembaga pemilik baris: `scope_id` langsung, atau lewat FK induk untuk tabel anak
// (mis. pembayaran → tagihan). Dipakai untuk menyaring daftar menurut lembaga aktif.
import type { Row } from "../core/types";
import { db } from "./db.svelte";
import { SCHEMA } from "./schema";
import { demo } from "../state/demo.svelte";
import { ALL_UNITS, FOUNDATION } from "./units";

const parentCache = new Map<string, { column: string; table: string } | null>();

/** Kolom pemilik lembaga untuk tabel yang tidak memakai nama `scope_id`. */
const UNIT_COLUMN: Record<string, string> = {
	core_context_memberships: "unit_id",
};

function parentOf(table: string): { column: string; table: string } | null {
	const cached = parentCache.get(table);
	if (cached !== undefined) return cached;
	const def = SCHEMA[table];
	let found: { column: string; table: string } | null = null;
	if (def && !def.columns.some((c) => c.name === "scope_id") && !UNIT_COLUMN[table]) {
		for (const col of def.columns) {
			if (col.ref && col.ref !== table && SCHEMA[col.ref] && !col.ref.startsWith("core_")) {
				found = { column: col.name, table: col.ref };
				break;
			}
		}
	}
	parentCache.set(table, found);
	return found;
}

/** Lembaga pemilik baris; null = data inti yayasan yang berlaku di semua lembaga. */
export function scopeOfRow(table: string, row: Row, depth = 0): string | null {
	const unitColumn = UNIT_COLUMN[table];
	if (unitColumn) return row[unitColumn] ? String(row[unitColumn]) : null;
	if (row.scope_id) return String(row.scope_id);
	if (depth > 3) return null;
	const parent = parentOf(table);
	if (!parent) return null;
	const owner = db.get(parent.table, row[parent.column]);
	return owner ? scopeOfRow(parent.table, owner, depth + 1) : null;
}

/** Baris terlihat di lembaga `unitId`? Data tingkat yayasan hanya tampil di tampilan seluruh yayasan. */
export function inUnit(table: string, row: Row, unitId: string): boolean {
	if (unitId === ALL_UNITS) return true;
	if (table === "core_users") return userInUnit(row.id, unitId);
	const owner = scopeOfRow(table, row);
	if (owner === null) return true;
	if (owner === FOUNDATION.id) return false;
	return owner === unitId;
}

export function userInUnit(userId: string, unitId: string): boolean {
	if (unitId === ALL_UNITS) return true;
	return db.all("core_context_memberships").some((m) => m.user_id === userId && (m.unit_id === unitId || m.scope_type === "FOUNDATION"));
}

/**
 * Alasan baris tidak boleh diubah dari ruang kerja aktif; null = boleh.
 * Admin Yayasan melihat semua lembaga, tetapi perubahan data lembaga tetap
 * dilakukan setelah memilih satu lembaga (sama seperti tambah data).
 */
export function writeBlockedReason(table: string, row: Row): string | null {
	const owner = scopeOfRow(table, row);
	const unit = demo.activeUnitId;
	if (!owner || owner === FOUNDATION.id) {
		return owner && unit !== ALL_UNITS ? "Data ini milik yayasan; pilih tampilan seluruh yayasan untuk mengubahnya." : null;
	}
	if (unit === ALL_UNITS) return "Pilih satu lembaga di bilah atas; perubahan data lembaga tidak dilakukan dari tampilan seluruh yayasan.";
	if (owner !== unit) return "Data ini milik lembaga lain. Pilih lembaga pemiliknya di bilah atas untuk mengubahnya.";
	return null;
}

/** Penugasan aktif seorang pengguna (untuk switch lembaga). */
export function membershipsOf(userId: string): Row[] {
	return db.where("core_context_memberships", (m) => m.user_id === userId && m.is_active === true);
}

/** Baris tabel di lembaga aktif (layar khusus yang membaca db langsung). */
export function scoped(table: string, predicate: (row: Row) => boolean = () => true): Row[] {
	const unit = demo.activeUnitId;
	return db.where(table, (r) => (unit === ALL_UNITS || inUnit(table, r, unit)) && predicate(r));
}

/** Rombel bawaan layar khusus: kelas wali persona bila ada di lembaga aktif, selain itu rombel pertama. */
export function defaultGroupId(): string {
	const home = db.persona.homeroomGroupId;
	const groups = scoped("edu_study_groups", (g) => g.group_type === "PRIMARY_HOMEROOM");
	return groups.some((g) => g.id === home) ? home : (groups[0]?.id ?? "");
}

/** Dompet pemilik pendaftaran peserta didik ini; satu dompet per orang dipakai di semua lembaga yayasan. */
export function walletOf(studentId: string): Row | undefined {
	const direct = db.first("mod_wallets", (w) => w.person_id === studentId);
	if (direct) return direct;
	const person = db.get("mod_students", studentId)?.person_id;
	if (!person) return undefined;
	const ids = new Set(db.where("mod_students", (s) => s.person_id === person).map((s) => s.id));
	return db.first("mod_wallets", (w) => ids.has(String(w.person_id)));
}
