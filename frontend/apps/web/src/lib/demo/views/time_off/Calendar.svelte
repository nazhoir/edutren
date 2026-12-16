<script lang="ts">
	import { DEMO_TODAY } from "../../core/format";
	import { DAY_NAMES, enumLabel, toneOf } from "../../core/labels";
	import { db } from "../../data/db.svelte";
	import { scoped } from "../../data/scope";
	import { refLabel } from "../../data/titles";
	import { demo } from "../../state/demo.svelte";
	import { ApiError, createQuery } from "../../state/query.svelte";
	import Button from "../../ui/Button.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import { BADGE } from "../../ui/tone";
	import type { CustomViewProps } from "../index";

	const { module, view }: CustomViewProps = $props();
	let offset = $state(0);
	const MONTHS = ["Januari", "Februari", "Maret", "April", "Mei", "Juni", "Juli", "Agustus", "September", "Oktober", "November", "Desember"];
	const base = $derived(new Date(Date.UTC(DEMO_TODAY.getUTCFullYear(), DEMO_TODAY.getUTCMonth() + offset, 1)));
	const cells = $derived.by(() => {
		const first = (base.getUTCDay() + 6) % 7;
		const days = new Date(Date.UTC(base.getUTCFullYear(), base.getUTCMonth() + 1, 0)).getUTCDate();
		return Array.from({ length: Math.ceil((first + days) / 7) * 7 }, (_, i) => {
			const d = i - first + 1;
			return d >= 1 && d <= days ? new Date(Date.UTC(base.getUTCFullYear(), base.getUTCMonth(), d)).toISOString().slice(0, 10) : null;
		});
	});
	const query = createQuery(() => {
		if (!demo.can("HR_READ")) throw new ApiError(403, "PERMISSION_DENIED", "Kalender cuti memerlukan izin HR_READ.");
		return scoped("mod_leave_requests", (r) => r.status !== "REJECTED");
	}, { isEmpty: () => false });
</script>

<PageHeader title={view.label} description="Cuti disetujui dan menunggu persetujuan per tanggal; bantu atur guru pengganti." icon="calendar" crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: module.label, href: `/demo/admin/modules/${module.code}` }, { label: view.label }]}>
	{#snippet actions()}
		<Button icon="chevron-left" label="Bulan sebelumnya" onclick={() => offset--} />
		<span class="flex min-h-11 items-center px-2 text-sm font-semibold">{MONTHS[base.getUTCMonth()]} {base.getUTCFullYear()}</span>
		<Button icon="chevron-right" label="Bulan berikutnya" onclick={() => offset++} />
	{/snippet}
</PageHeader>

<QueryView {query} skeleton="cards">
	{#snippet children(rows)}
		<div class="overflow-x-auto rounded-lg border border-slate-200 bg-white">
			<div class="grid min-w-[700px] grid-cols-7 border-b border-slate-200 bg-slate-50 text-center text-xs font-semibold text-slate-600">
				{#each [1, 2, 3, 4, 5, 6, 0] as d}<div class="py-2">{DAY_NAMES[d]}</div>{/each}
			</div>
			<div class="grid min-w-[700px] grid-cols-7">
				{#each cells as date, i (i)}
					{@const items = date ? rows.filter((r) => String(r.start_date) <= date && String(r.end_date) >= date) : []}
					<div class="min-h-24 border-r border-b border-slate-100 p-1.5 {date === '2026-12-11' ? 'bg-teal-50/60' : ''}">
						{#if date}
							<p class="text-xs {date === '2026-12-11' ? 'font-bold text-teal-800' : 'text-slate-500'}">{Number(date.slice(8))}</p>
							<ul class="mt-1 space-y-1">
								{#each items.slice(0, 3) as r (r.id)}<li><a href="/demo/admin/modules/time_off/permohonan/{r.id}" class="block truncate rounded px-1.5 py-0.5 text-[11px] ring-1 ring-inset {BADGE[toneOf(r.status)]}" title="{refLabel('mod_employees', r.employee_id)} · {r.leave_type} · {enumLabel(r.status)}">{String(refLabel("mod_employees", r.employee_id)).split(",")[0]}</a></li>{/each}
								{#if items.length > 3}<li class="text-[11px] text-slate-500">+{items.length - 3} lainnya</li>{/if}
							</ul>
						{/if}
					</div>
				{/each}
			</div>
		</div>
		<p class="mt-2 text-xs text-slate-500">Hijau = disetujui · kuning = menunggu. Klik nama untuk membuka permohonan.</p>
	{/snippet}
</QueryView>
