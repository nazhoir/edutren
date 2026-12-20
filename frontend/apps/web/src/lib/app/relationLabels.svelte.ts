// Cache label relasi untuk UI nyata: kolom *_id ditampilkan sebagai nama/kode, bukan UUID.
// Satu permintaan daftar per tabel (limit kecil), lalu id -> label. Gagal senyap agar
// daftar tetap tampil walau relasi tidak boleh dibaca peran ini.
import { SvelteMap } from "svelte/reactivity";
import { session } from "#lib";
import { readEndpointForTable } from "./adapter";
import { tableModule } from "./capabilities";

const LIMIT = 500;
const TITLE_KEYS = [
	"full_name",
	"name",
	"title",
	"label",
	"holder_name",
	"subject",
	"code",
	"barcode",
	"invoice_number",
	"journal_number",
	"registration_number",
	"transfer_number",
	"period",
];

/** Peta tabel -> (id -> label). Reaktif agar sel ikut diperbarui saat muat selesai. */
export const relationMaps = new SvelteMap<string, SvelteMap<string, string>>();
/** Tabel yang sudah diminta (mencegah permintaan berulang). */
const requested = new Set<string>();

function labelOf(row: Record<string, unknown>): string {
	for (const key of TITLE_KEYS) {
		const value = row[key];
		if (value !== null && value !== undefined && String(value).trim() !== "") {
			return String(value);
		}
	}
	return String(row.id ?? "").slice(0, 8);
}

async function fetchLabels(table: string): Promise<void> {
	const map = new SvelteMap<string, string>();
	relationMaps.set(table, map);
	// Tabel milik modul yang belum dipasang tidak mungkin dibaca (403); lewati
	// tanpa permintaan agar konsol bersih dan sel tetap menampilkan id pendek.
	const owner = tableModule(table);
	if (owner && !session.enabledModules.includes(owner)) return;
	// Label relasi boleh berasal dari rute langsung atau jalur generik `/rows`.
	const base = readEndpointForTable(table);
	if (!base) return;
	try {
		const qs = new URLSearchParams({ limit: String(LIMIT) });
		const body = await session.client.apiList<{
			data?: unknown[] | { items?: unknown[] };
		}>(base, qs.toString());
		const list = Array.isArray(body.data)
			? body.data
			: (body.data?.items ?? []);
		for (const row of list as Record<string, unknown>[]) {
			if (row?.id != null) map.set(String(row.id), labelOf(row));
		}
	} catch {
		// relasi opsional: sel menampilkan id pendek
	}
}

/** Pastikan tabel relasi dimuat; aman dipanggil berulang. */
export function ensureRelationLabels(tables: Iterable<string>): void {
	for (const table of new Set(tables)) {
		if (!table || requested.has(table)) continue;
		requested.add(table);
		void fetchLabels(table);
	}
}

/** Label id pada tabel; `null` bila belum dimuat. */
export function relationLabel(
	table: string | undefined,
	id: unknown,
): string | null {
	if (!table || id === null || id === undefined || id === "") return null;
	return relationMaps.get(table)?.get(String(id)) ?? null;
}

/** Kosongkan cache agar label segar setelah tulis. */
export function invalidateRelationLabels(): void {
	relationMaps.clear();
	requested.clear();
}
