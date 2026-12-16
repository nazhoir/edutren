<script lang="ts">
	import { DEMO_TODAY, dateId, rupiah, toDate } from "../../core/format";
	import QrCode from "../../ui/QrCode.svelte";
	import type { PanelProps } from "./index";

	const { row }: PanelProps = $props();
	const cost = $derived(Number(row.purchase_minor));
	const months = $derived(Number(row.useful_life_months));
	const monthly = $derived(months ? Math.round(cost / months) : 0);
	const acquired = $derived(toDate(row.acquired_at) ?? DEMO_TODAY);
	const elapsed = $derived(Math.max(0, Math.min(months, Math.floor((DEMO_TODAY.getTime() - acquired.getTime()) / (30.44 * 86_400_000)))));
	const years = $derived(Array.from({ length: Math.ceil(months / 12) }, (_, i) => ({ year: acquired.getUTCFullYear() + i, dep: Math.min(cost - monthly * 12 * i, monthly * 12), book: Math.max(0, cost - monthly * 12 * (i + 1)) })));
</script>

<div class="grid gap-4 lg:grid-cols-[1fr_16rem]">
	<section class="rounded-lg border border-slate-200 bg-white p-4">
		<h3 class="text-sm font-semibold">Penyusutan garis lurus</h3>
		<dl class="mt-2 grid grid-cols-2 gap-3 text-sm sm:grid-cols-4">
			<div><dt class="text-xs text-slate-500">Nilai perolehan</dt><dd class="font-medium">{rupiah(cost)}</dd></div>
			<div><dt class="text-xs text-slate-500">Per bulan</dt><dd class="font-medium">{rupiah(monthly)}</dd></div>
			<div><dt class="text-xs text-slate-500">Sudah disusutkan</dt><dd class="font-medium">{elapsed} bulan</dd></div>
			<div><dt class="text-xs text-slate-500">Nilai buku kini</dt><dd class="font-semibold text-teal-800">{rupiah(Math.max(0, cost - monthly * elapsed))}</dd></div>
		</dl>
		<table class="mt-4 w-full text-sm"><thead class="text-left text-xs text-slate-500"><tr><th class="py-1">Tahun</th><th class="py-1 text-right">Penyusutan</th><th class="py-1 text-right">Nilai buku akhir</th></tr></thead>
			<tbody>{#each years as y}<tr class="border-t border-slate-100 {y.year === DEMO_TODAY.getUTCFullYear() ? 'bg-teal-50/50' : ''}"><td class="py-1.5">{y.year}</td><td class="py-1.5 text-right tabular-nums">{rupiah(y.dep)}</td><td class="py-1.5 text-right tabular-nums">{rupiah(y.book)}</td></tr>{/each}</tbody>
		</table>
	</section>
	<section class="flex flex-col items-center rounded-lg border border-slate-200 bg-white p-4 text-center">
		<h3 class="text-sm font-semibold">Label aset</h3>
		<div class="mt-3 rounded border border-dashed border-slate-300 p-3"><QrCode value="ASSET:{row.asset_code}" size={120} label="QR aset" /><p class="mt-1 font-mono text-xs">{row.asset_code}</p><p class="text-[11px] text-slate-500">{row.name}</p></div>
		<p class="mt-2 text-xs text-slate-500">Diperoleh {dateId(row.acquired_at)}</p>
		<button type="button" class="mt-2 text-sm text-teal-800 hover:underline" onclick={() => window.print()}>Cetak label</button>
	</section>
</div>
