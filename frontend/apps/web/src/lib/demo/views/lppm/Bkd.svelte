<script lang="ts">
	// Rekap BKD dosen per periode: SKS per kategori, total, dan kepatuhan (12–16 SKS, penelitian/pengabdian ada).
	import { db } from "../../data/db.svelte";
	import { refLabel } from "../../data/titles";
	import { demo } from "../../state/demo.svelte";
	import { ApiError, createQuery } from "../../state/query.svelte";
	import Button from "../../ui/Button.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";
	import type { CustomViewProps } from "../index";

	const { module, view }: CustomViewProps = $props();
	let period = $state("2026/2027 Ganjil");
	const query = createQuery(() => {
		if (!demo.can("ACADEMIC_READ")) throw new ApiError(403, "PERMISSION_DENIED", "BKD memerlukan izin ACADEMIC_READ.");
		return db.where("lppm_bkd_summaries", (b) => b.period_label === period);
	});
	const KEYS = ["pendidikan_sks", "penelitian_sks", "pengabdian_sks", "penunjang_sks"] as const;
	const total = (b: Record<string, unknown>) => KEYS.reduce((s, k) => s + Number(b[k] ?? 0), 0);
	function verdict(b: Record<string, unknown>): { v: string; l: string; tone: "success" | "warning" | "danger" } {
		const t = total(b);
		if (Number(b.penelitian_sks) === 0 || Number(b.pengabdian_sks) === 0) return { v: "WARNING", l: "Tri dharma belum lengkap", tone: "warning" };
		if (t < 12) return { v: "REJECTED", l: "Kurang dari 12 SKS", tone: "danger" };
		if (t > 16) return { v: "WARNING", l: "Lebih dari 16 SKS", tone: "warning" };
		return { v: "SUCCESS", l: "Memenuhi", tone: "success" };
	}
</script>

<PageHeader title={view.label} description="Beban kerja dosen per periode; data dapat dikirim ke SISTER (target)." icon="table" crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: module.label, href: `/demo/admin/modules/${module.code}` }, { label: view.label }]}>
	{#snippet actions()}
		<label class="sr-only" for="bkd-p">Periode</label>
		<select id="bkd-p" bind:value={period} class="min-h-11 rounded-md border border-slate-300 bg-white px-3 text-sm"><option>2026/2027 Ganjil</option><option>2025/2026 Genap</option></select>
		{#if demo.can("ACADEMIC_WRITE")}<Button variant="primary" icon="plus" href="/demo/admin/modules/lppm_activities/bkd-data/baru">Isi BKD</Button>{/if}
	{/snippet}
</PageHeader>

<QueryView {query} skeleton="table" emptyTitle="Belum ada BKD periode ini" emptyDescription="Dosen mengisi BKD per semester; data akan muncul setelah diisi.">
	{#snippet children(rows)}
		<div class="overflow-x-auto rounded-lg border border-slate-200 bg-white">
			<table class="w-full min-w-[720px] text-sm">
				<caption class="sr-only">Rekap BKD</caption>
				<thead class="bg-slate-50 text-left text-xs text-slate-600"><tr><th class="px-3 py-2">Dosen</th><th class="px-3 py-2 text-right">Pendidikan</th><th class="px-3 py-2 text-right">Penelitian</th><th class="px-3 py-2 text-right">Pengabdian</th><th class="px-3 py-2 text-right">Penunjang</th><th class="px-3 py-2 text-right">Total</th><th class="px-3 py-2">Kesimpulan</th></tr></thead>
				<tbody>
					{#each rows as b (b.id)}
						{@const v = verdict(b)}
						<tr class="border-t border-slate-100"><td class="px-3 py-2 font-medium"><a class="text-teal-800 hover:underline" href="/demo/admin/modules/lppm_activities/bkd-data/{b.id}">{refLabel("mod_employees", b.employee_id)}</a></td>{#each KEYS as k}<td class="px-3 py-2 text-right tabular-nums">{b[k]}</td>{/each}<td class="px-3 py-2 text-right font-semibold tabular-nums">{total(b)}</td><td class="px-3 py-2"><StatusBadge value={v.v} label={v.l} tone={v.tone} /></td></tr>
					{/each}
				</tbody>
			</table>
		</div>
	{/snippet}
</QueryView>
