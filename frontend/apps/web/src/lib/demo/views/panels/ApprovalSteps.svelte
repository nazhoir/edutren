<script lang="ts">
	import { enumLabel } from "../../core/labels";
	import { db } from "../../data/db.svelte";
	import { titleOf } from "../../data/titles";
	import { APPROVAL_ENTITY } from "../../data/workflows";
	import { detailHref, moduleByCode } from "../../modules/registry";
	import Icon from "../../ui/Icon.svelte";
	import type { PanelProps } from "./index";

	const { row }: PanelProps = $props();
	const ENTITY = APPROVAL_ENTITY;
	const steps = $derived(db.where("mod_approval_steps", (s) => s.category_id === row.category_id).sort((a, b) => Number(a.step_order) - Number(b.step_order)));
	const table = $derived(ENTITY[String(row.module_code)]);
	const entity = $derived(table ? db.get(table, row.entity_id) : undefined);
</script>

<div class="grid gap-4 lg:grid-cols-2">
	<section class="rounded-lg border border-slate-200 bg-white p-4">
		<h3 class="text-sm font-semibold">Langkah persetujuan</h3>
		<ol class="mt-3 space-y-3">
			{#each steps as s (s.id)}
				{@const done = row.status === "APPROVED" || Number(row.current_step) > Number(s.step_order)}
				{@const now = row.status === "PENDING" && Number(row.current_step) === Number(s.step_order)}
				<li class="flex items-start gap-3">
					<span class="grid size-7 place-items-center rounded-full text-xs font-semibold {done ? 'bg-emerald-100 text-emerald-800' : now ? 'bg-teal-700 text-white' : 'bg-slate-100 text-slate-500'}">{#if done}<Icon name="check" size={14} />{:else}{s.step_order}{/if}</span>
					<div><p class="text-sm font-medium">{s.approver_role}</p><p class="text-xs text-slate-500">{done ? "Disetujui" : now ? "Menunggu keputusan" : row.status === "REJECTED" ? "Dihentikan (ditolak)" : "Belum sampai"}</p></div>
				</li>
			{/each}
		</ol>
		<p class="mt-3 text-xs text-slate-500">Status: {enumLabel(row.status)}. Minta revisi mengembalikan ke langkah 1.</p>
	</section>
	<section class="rounded-lg border border-slate-200 bg-white p-4">
		<h3 class="text-sm font-semibold">Data asal ({moduleByCode(String(row.module_code))?.label ?? row.module_code})</h3>
		{#if entity && table}
			<p class="mt-2 text-sm font-medium">{titleOf(table, entity)}</p>
			{#if detailHref(table, entity.id)}<a class="mt-2 inline-flex items-center gap-1 text-sm text-teal-800 hover:underline" href={detailHref(table, entity.id)}>Buka data asal <Icon name="arrow-right" size={14} /></a>{/if}
		{:else}
			<p class="mt-2 text-sm text-slate-600">Data asal tidak ditemukan atau modulnya nonaktif.</p>
		{/if}
	</section>
</div>
