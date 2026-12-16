<script lang="ts">
	// Bangkitkan tabel LKPS dari modul sumber (hitungan, bukan salinan data) + simulasi skor.
	import { relative } from "../../core/format";
	import { db } from "../../data/db.svelte";
	import { demo } from "../../state/demo.svelte";
	import { perform } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import type { PanelProps } from "./index";

	const { row }: PanelProps = $props();
	const SOURCES: [string, string, string, string][] = [
		["STUDENTS", "Mahasiswa aktif", "mod_students", "students"],
		["EMPLOYEES", "Dosen & tendik", "mod_employees", "employees"],
		["GRANTS", "Hibah penelitian/PkM", "lppm_grants", "lppm_activities"],
		["THESES", "Tugas akhir", "pt_theses", "academic"],
		["PUBLICATIONS", "Luaran & publikasi", "lppm_outputs_hki", "lppm_activities"],
		["COURSES", "Kelas daring", "lms_courses", "elearning"],
	];
	const snapshot = (code: string) => db.first("qa_lkps_snapshots", (s) => s.accreditation_id === row.id && s.table_code === code);

	async function generate(code: string, table: string, source: string) {
		await perform(() => {
			if (!demo.isActive(source)) throw new Error(`SOURCE_MODULE_INACTIVE|Modul sumber ${source} tidak aktif; tabel ${code} tidak dapat dibangkitkan.`);
			const existing = snapshot(code);
			const values = { accreditation_id: row.id, table_code: code, payload: { count: db.count(table) }, source_modules: [source], score_simulation: null, generated_at: new Date().toISOString() };
			return existing ? db.update("qa_lkps_snapshots", existing.id, values) : db.insert("qa_lkps_snapshots", values);
		}, { success: `Tabel ${code} dibangkitkan ulang.` });
	}
</script>

<div class="space-y-4">
	<Banner tone="info">Snapshot menyimpan hitungan dari modul sumber pada waktu dibangkitkan; data sumber tidak disalin.</Banner>
	<div class="overflow-x-auto rounded-lg border border-slate-200 bg-white">
		<table class="w-full min-w-[620px] text-sm">
			<thead class="bg-slate-50 text-left text-xs text-slate-600"><tr><th class="px-3 py-2">Tabel</th><th class="px-3 py-2">Sumber</th><th class="px-3 py-2 text-right">Jumlah</th><th class="px-3 py-2">Dibangkitkan</th><th class="px-3 py-2"><span class="sr-only">Aksi</span></th></tr></thead>
			<tbody>
				{#each SOURCES as [code, label, table, source]}
					{@const s = snapshot(code)}
					<tr class="border-t border-slate-100"><td class="px-3 py-2"><span class="font-mono text-xs">{code}</span><span class="block">{label}</span></td><td class="px-3 py-2">{source}{#if !demo.isActive(source)}<span class="ml-1 text-xs text-rose-700">(nonaktif)</span>{/if}</td><td class="px-3 py-2 text-right tabular-nums">{s ? (s.payload as Record<string, unknown>).count : "—"}</td><td class="px-3 py-2 text-xs text-slate-600">{s ? relative(s.generated_at) : "Belum"}</td><td class="px-3 py-2 text-right"><Button size="sm" variant="subtle" icon="refresh" reason={demo.can("ACADEMIC_WRITE") ? null : "Memerlukan izin ACADEMIC_WRITE."} onclick={() => generate(code, table, source)}>{s ? "Bangkitkan ulang" : "Bangkitkan"}</Button></td></tr>
				{/each}
			</tbody>
		</table>
	</div>
	{#if row.score}<p class="text-sm">Skor akreditasi tercatat: <strong>{row.score}</strong> ({Number(row.score) >= 361 ? "Unggul" : Number(row.score) >= 301 ? "Baik sekali" : "Baik"}).</p>{/if}
</div>
