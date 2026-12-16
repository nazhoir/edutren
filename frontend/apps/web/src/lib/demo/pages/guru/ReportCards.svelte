<script lang="ts">
	// Rapor wali kelas: kelengkapan nilai, catatan wali, terbitkan per siswa/massal, pratinjau.
	import type { Row } from "../../core/types";
	import { bulkAction } from "../../data/api";
	import { db } from "../../data/db.svelte";
	import { actionsFor } from "../../data/workflows";
	import { createQuery, perform } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import Dialog from "../../ui/Dialog.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";
	import ReportCardDoc from "../../widgets/ReportCardDoc.svelte";
	import { homeroom, studentsOf } from "./ctx";

	let preview = $state<Row | null>(null);
	let noteFor = $state<Row | null>(null);
	let noteText = $state("");
	const publish = actionsFor("rpt_cards").find((a) => a.key === "publish");
	const query = createQuery(() => {
		const group = homeroom();
		const students = group ? studentsOf(group.id) : [];
		return students.map((s) => ({ student: s, card: db.first("rpt_cards", (c) => c.student_id === s.id && c.period_id === db.persona.activePeriodId) }));
	});
	const completeness = (s: Row) => {
		const comps = db.where("grd_components", (c) => c.study_group_id === s.study_group_id);
		const filled = comps.filter((c) => db.first("grd_scores", (x) => x.component_id === c.id && x.student_id === s.id && x.status === "FINAL")).length;
		return { filled, total: comps.length };
	};

	async function publishAll(rows: { card: Row | undefined }[]) {
		if (!publish) return;
		const ids = rows.map((r) => r.card).filter((c): c is Row => !!c && c.status === "DRAFT").map((c) => c.id);
		await perform(() => bulkAction("rpt_cards", ids, publish, {}), { success: (r) => `${r.ok.length} rapor terbit; siswa & wali dapat melihat di portal.` });
	}

	async function saveNote() {
		if (!noteFor) return;
		const card = noteFor;
		await perform(() => db.update("rpt_cards", card.id, { payload: { ...((card.payload ?? {}) as object), catatan_wali: noteText } }), { success: "Catatan wali kelas disimpan." });
		noteFor = null;
	}
</script>

<PageHeader title="Rapor {homeroom()?.name}" description="Semester ganjil 2026/2027 · pembagian rapor Sabtu, 19 Desember 2026." icon="file-text" crumbs={[{ label: "Beranda", href: "/demo/teacher" }, { label: "Rapor" }]} />

<QueryView {query} skeleton="table">
	{#snippet children(rows)}
		{@const incomplete = rows.filter((r) => { const c = completeness(r.student); return c.filled < c.total; }).length}
		{#if incomplete}<div class="mb-3"><Banner tone="warning" title="{incomplete} rapor belum lengkap">Masih ada nilai mapel yang belum dikunci guru mapel. Rapor tetap dapat diterbitkan; nilai kosong tampil “—”.</Banner></div>{/if}
		<div class="mb-3 flex justify-end"><Button variant="primary" icon="send" onclick={() => publishAll(rows)} reason={rows.some((r) => r.card?.status === "DRAFT") ? null : "Semua rapor sudah terbit."}>Terbitkan semua draf</Button></div>
		<div class="overflow-x-auto rounded-lg border border-slate-200 bg-white">
			<table class="w-full min-w-[640px] text-sm">
				<thead class="bg-slate-50 text-left text-xs text-slate-600"><tr><th class="px-3 py-2">Peserta didik</th><th class="px-3 py-2">Kelengkapan nilai</th><th class="px-3 py-2">Catatan wali</th><th class="px-3 py-2">Status</th><th class="px-3 py-2"><span class="sr-only">Aksi</span></th></tr></thead>
				<tbody>
					{#each rows as { student, card } (student.id)}
						{@const c = completeness(student)}
						<tr class="border-t border-slate-100">
							<td class="px-3 py-2 font-medium">{student.full_name}</td>
							<td class="px-3 py-2"><span class="tabular-nums {c.filled < c.total ? 'text-amber-800' : 'text-emerald-700'}">{c.filled}/{c.total} komponen final</span></td>
							<td class="max-w-56 truncate px-3 py-2 text-xs text-slate-600">{(card?.payload as Record<string, unknown> | undefined)?.catatan_wali ?? "—"}</td>
							<td class="px-3 py-2">{#if card}<StatusBadge value={card.status} />{:else}<span class="text-xs text-slate-500">Belum dibuat</span>{/if}</td>
							<td class="px-3 py-2 text-right whitespace-nowrap">
								{#if card}
									<Button size="sm" variant="ghost" onclick={() => (preview = card)}>Pratinjau</Button>
									<Button size="sm" variant="ghost" onclick={() => { noteFor = card; noteText = String((card.payload as Record<string, unknown>)?.catatan_wali ?? ""); }} reason={card.status === "PUBLISHED" ? "Rapor sudah terbit." : null}>Catatan</Button>
								{/if}
							</td>
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
	{/snippet}
</QueryView>

<Dialog open={!!preview} title="Pratinjau rapor" size="xl" onClose={() => (preview = null)}>
	{#if preview}<ReportCardDoc card={preview} />{/if}
	{#snippet footer()}<Button icon="printer" onclick={() => window.print()}>Cetak</Button><Button variant="primary" onclick={() => (preview = null)}>Tutup</Button>{/snippet}
</Dialog>
<Dialog open={!!noteFor} title="Catatan wali kelas" size="md" onClose={() => (noteFor = null)}>
	<label class="block text-sm"><span class="mb-1 block font-medium">Catatan (tampil di rapor)</span><textarea bind:value={noteText} rows="4" maxlength="400" class="w-full rounded-md border border-slate-300 px-3 py-2"></textarea><span class="text-xs text-slate-500">{noteText.length}/400</span></label>
	{#snippet footer()}<Button onclick={() => (noteFor = null)}>Batal</Button><Button variant="primary" onclick={saveNote}>Simpan</Button>{/snippet}
</Dialog>
