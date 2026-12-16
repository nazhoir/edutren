<script lang="ts">
	import { enumLabel } from "../../core/labels";
	import { db } from "../../data/db.svelte";
	import { scoped } from "../../data/scope";
	import { refLabel } from "../../data/titles";
	import { demo } from "../../state/demo.svelte";
	import { ApiError, createQuery } from "../../state/query.svelte";
	import Button from "../../ui/Button.svelte";
	import Icon from "../../ui/Icon.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import Progress from "../../ui/Progress.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import type { CustomViewProps } from "../index";

	const { module, view }: CustomViewProps = $props();
	let open = $state<string | null>(null);
	const query = createQuery(() => {
		if (!demo.can("ACADEMIC_READ")) throw new ApiError(403, "PERMISSION_DENIED", "Hunian asrama memerlukan izin ACADEMIC_READ.");
		return scoped("edu_dormitories").map((d) => ({ dorm: d, residents: db.where("edu_dorm_placements", (p) => p.dormitory_id === d.id && p.status === "ACTIVE") }));
	});
	const outside = $derived(db.count("edu_leave_permits", (p) => p.status === "APPROVED"));
</script>

<PageHeader title={view.label} description="Kapasitas dikunci saat penempatan (SELECT … FOR UPDATE); asrama putra/putri dipisah." icon="grid" crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: module.label, href: `/demo/admin/modules/${module.code}` }, { label: view.label }]}>
	{#snippet actions()}
		<span class="flex min-h-11 items-center gap-2 rounded-md bg-amber-50 px-3 text-sm text-amber-900"><Icon name="door" size={16} />{outside} santri sedang izin keluar</span>
		{#if demo.can("ACADEMIC_WRITE")}<Button variant="primary" icon="plus" href="/demo/admin/modules/boarding/penempatan/baru">Tempatkan santri</Button>{/if}
	{/snippet}
</PageHeader>

<QueryView {query} skeleton="cards">
	{#snippet children(items)}
		<div class="grid gap-4 md:grid-cols-2 xl:grid-cols-3">
			{#each items as { dorm, residents } (dorm.id)}
				{@const pct = (residents.length / Number(dorm.capacity)) * 100}
				<section class="rounded-lg border border-slate-200 bg-white p-4">
					<div class="flex items-start justify-between gap-2"><div><h2 class="font-semibold text-slate-900">{dorm.name}</h2><p class="text-xs text-slate-500">{enumLabel(dorm.gender)} · kapasitas {dorm.capacity}</p></div><span class="rounded-full px-2 py-0.5 text-xs font-medium {pct >= 100 ? 'bg-rose-50 text-rose-800' : pct >= 85 ? 'bg-amber-50 text-amber-900' : 'bg-emerald-50 text-emerald-800'}">{pct >= 100 ? "Penuh" : `${Number(dorm.capacity) - residents.length} kosong`}</span></div>
					<div class="mt-3"><Progress value={residents.length} max={Number(dorm.capacity)} tone={pct >= 100 ? "danger" : pct >= 85 ? "warning" : "accent"} label="{residents.length}/{dorm.capacity} terisi" showValue /></div>
					<button type="button" class="mt-3 text-sm text-teal-800 hover:underline" aria-expanded={open === dorm.id} onclick={() => (open = open === dorm.id ? null : dorm.id)}>{open === dorm.id ? "Sembunyikan penghuni" : `Lihat ${residents.length} penghuni`}</button>
					{#if open === dorm.id}
						<ul class="mt-2 max-h-56 divide-y divide-slate-100 overflow-y-auto text-sm">{#each residents as r (r.id)}<li class="flex justify-between py-1.5"><a class="text-slate-800 hover:text-teal-800" href="/demo/admin/modules/boarding/penempatan/{r.id}">{refLabel("mod_students", r.student_id)}</a><span class="text-xs text-slate-500">{r.room}</span></li>{:else}<li class="py-2 text-slate-500">Belum ada penghuni.</li>{/each}</ul>
					{/if}
				</section>
			{/each}
		</div>
	{/snippet}
</QueryView>
