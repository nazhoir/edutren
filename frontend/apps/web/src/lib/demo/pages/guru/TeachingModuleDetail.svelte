<script lang="ts">
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { availableActions, type RowAction } from "../../data/workflows";
	import { demo } from "../../state/demo.svelte";
	import { ApiError, createQuery } from "../../state/query.svelte";
	import ActionDialog from "../../ui/ActionDialog.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import Timeline from "../../ui/Timeline.svelte";
	import TeachingModuleDoc from "../../widgets/TeachingModuleDoc.svelte";

	interface Props {
		id: string;
	}

	const { id }: Props = $props();
	let action = $state<RowAction | null>(null);
	let target = $state<Row[]>([]);
	const query = createQuery(() => {
		const m = db.get("cur_teaching_modules", id);
		if (!m) throw new ApiError(404, "NOT_FOUND", "Modul ajar tidak ditemukan.");
		return m;
	});
</script>

<QueryView {query} skeleton="detail">
	{#snippet children(m)}
		<PageHeader title={String(m.title)} crumbs={[{ label: "Beranda", href: "/demo/teacher" }, { label: "Modul ajar", href: "/demo/teacher/modul-ajar" }, { label: String(m.title) }]}>
			{#snippet actions()}{#each availableActions("cur_teaching_modules", m).filter((a) => demo.can(a.permission, "guru")) as a (a.key)}<Button variant="primary" onclick={() => { target = [m]; action = a; }}>{a.label}</Button>{/each}<Button icon="printer" onclick={() => window.print()}>Cetak</Button>{/snippet}
		</PageHeader>
		{#if m.status === "SUBMITTED"}<div class="mb-3"><Banner tone="info">Menunggu telaah kepala sekolah. Anda akan mendapat notifikasi bila disetujui atau dikembalikan.</Banner></div>{:else if m.status === "APPROVED"}<div class="mb-3"><Banner tone="success">Disetujui. Terbitkan ke kelas daring (memerlukan peran penerbit konten).</Banner></div>{/if}
		<TeachingModuleDoc module={m} />
		<section class="mt-4 rounded-lg border border-slate-200 bg-white p-4"><h2 class="mb-2 text-sm font-semibold">Riwayat</h2><Timeline entityId={m.id} /></section>
		<ActionDialog table="cur_teaching_modules" rows={target} {action} onClose={() => (action = null)} />
	{/snippet}
</QueryView>
