<script lang="ts">
	// Usulan kenaikan kelas oleh wali kelas: rekomendasi sistem + usulan wali kelas (naik/tidak naik dengan
	// alasan) untuk rombel binaan; keputusan final di rapat pleno dewan guru.
	import { enumLabel } from "../../core/labels";
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { actionsFor, type RowAction } from "../../data/workflows";
	import { createQuery, perform } from "../../state/query.svelte";
	import ActionDialog from "../../ui/ActionDialog.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";
	import { homeroom } from "./ctx";

	let target = $state<Row[]>([]);
	let action = $state<RowAction | null>(null);
	const group = $derived(homeroom());
	const batch = $derived(db.first("edu_promotion_batches", (b) => b.scope_id === group?.scope_id && b.kind === "KENAIKAN" && b.status === "DRAFT"));
	const query = createQuery(() => (batch && group ? db.where("edu_promotion_items", (i) => i.batch_id === batch.id && i.from_group_id === group.id).sort((a, b) => String(db.get("mod_students", a.student_id)?.full_name).localeCompare(String(db.get("mod_students", b.student_id)?.full_name))) : []), { isEmpty: (rows) => rows.length === 0 });

	async function naik(item: Row) {
		await perform(() => db.update("edu_promotion_items", item.id, { decision: "NAIK", reason: null }), { success: `${String(db.get("mod_students", item.student_id)?.full_name)} diusulkan naik.` });
	}

	function tinggal(item: Row) {
		target = [item];
		action = actionsFor("edu_promotion_items").find((a) => a.key === "tinggal") ?? null;
	}
</script>

<PageHeader title="Usulan kenaikan kelas" description="Rombel binaan {group?.name ?? '—'}. Usulan Anda dibahas di rapat pleno; alasan tidak naik wajib dan dicatat di berita acara." icon="trophy" crumbs={[{ label: "Beranda", href: "/demo/teacher" }, { label: "Kenaikan kelas" }]} />

{#if !batch}
	<Banner tone="info">Belum ada proses kenaikan kelas yang dibuka oleh wakasek kurikulum.</Banner>
{:else}
	<QueryView {query} skeleton="list" emptyTitle="Belum ada data" emptyDescription="Rombel Anda belum masuk proses ini.">
		{#snippet children(items)}
			<p class="mb-2 text-sm text-slate-600">{items.filter((i) => i.decision !== "PENDING").length}/{items.length} sudah diusulkan · kriteria: mapel &lt; KKTP ≤ 4, kehadiran ≥ 85%.</p>
			<ul class="divide-y divide-slate-100 rounded-lg border border-slate-200 bg-white">
				{#each items as i (i.id)}
					{@const s = db.get("mod_students", i.student_id)}
					<li class="flex flex-wrap items-center gap-2 px-3 py-2.5 sm:px-4">
						<span class="min-w-0 flex-1"><span class="block truncate text-sm font-medium">{s?.full_name}</span><span class="block text-xs text-slate-500">rata-rata {i.average_score ?? "—"} · hadir {i.attendance_pct ?? "—"}% · {i.below_kktp_count} nilai &lt; KKTP · rekomendasi {enumLabel(i.recommendation).toLowerCase()}</span>{#if i.reason}<span class="block text-xs text-rose-800">{i.reason}</span>{/if}</span>
						<StatusBadge value={i.decision} />
						<Button size="sm" variant={i.decision === "NAIK" ? "subtle" : "secondary"} disabled={i.decision === "NAIK"} onclick={() => naik(i)}>Naik</Button>
						<Button size="sm" variant="danger" disabled={i.decision === "TINGGAL"} onclick={() => tinggal(i)}>Tidak naik</Button>
					</li>
				{/each}
			</ul>
		{/snippet}
	</QueryView>
{/if}
<ActionDialog table="edu_promotion_items" rows={target} {action} onClose={() => (action = null)} />
