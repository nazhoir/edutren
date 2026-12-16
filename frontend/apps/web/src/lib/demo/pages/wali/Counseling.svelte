<script lang="ts">
	// BK untuk wali: hanya sesi/kasus yang dibagikan konselor + panggilan orang tua (konfirmasi kehadiran).
	import { dateId, dateTimeId } from "../../core/format";
	import { db } from "../../data/db.svelte";
	import { createQuery, perform } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";
	import { wali } from "./ctx.svelte";

	let confirmed = $state<Record<string, string>>({});
	const query = createQuery(() => ({
		sessions: db.where("bk_sessions", (s) => s.student_id === wali.currentId && !!s.share_with_guardian),
		cases: db.where("bk_cases", (c) => c.student_id === wali.currentId && !!c.share_with_guardian),
		summons: db.where("bk_parent_summons", (s) => s.student_id === wali.currentId),
	}), { isEmpty: (d) => d.sessions.length + d.cases.length + d.summons.length === 0 });
</script>

<PageHeader title="Konseling (BK)" description="Hanya informasi yang dibagikan guru BK yang tampil di sini; catatan rahasia tetap di konselor." icon="heart" crumbs={[{ label: "Beranda", href: "/demo/guardian" }, { label: "Konseling" }]} />

<QueryView {query} skeleton="list" emptyTitle="Tidak ada informasi BK" emptyDescription="Guru BK belum membagikan informasi apa pun tentang anak Anda.">
	{#snippet children(d)}
		{#each d.summons as s (s.id)}
			<div class="mb-3"><Banner tone="danger" title="Undangan orang tua — {s.level}">{s.reason}. Diterbitkan {dateId(s.issued_on)}.{#snippet actions()}{#if confirmed[s.id]}<span class="text-sm font-medium">{confirmed[s.id]}</span>{:else}<Button size="sm" variant="primary" onclick={async () => { const r = await perform(() => true, { success: "Kehadiran dikonfirmasi; wali kelas diberi tahu." }); if (r.ok) confirmed = { ...confirmed, [s.id]: "Akan hadir ✓" }; }}>Saya akan hadir</Button><Button size="sm" onclick={() => (confirmed = { ...confirmed, [s.id]: "Minta jadwal ulang (terkirim)" })}>Minta jadwal lain</Button>{/if}{/snippet}</Banner></div>
		{/each}
		{#if d.cases.length}
			<section class="mb-4 rounded-lg border border-slate-200 bg-white p-4"><h2 class="text-sm font-semibold">Pendampingan</h2><ul class="mt-2 space-y-2">{#each d.cases as c (c.id)}<li class="rounded-md bg-slate-50 p-3 text-sm"><div class="flex justify-between gap-2"><span>{c.summary}</span><StatusBadge value={c.status} /></div></li>{/each}</ul></section>
		{/if}
		<section class="rounded-lg border border-slate-200 bg-white p-4"><h2 class="text-sm font-semibold">Sesi konseling</h2><ul class="mt-2 divide-y divide-slate-100 text-sm">{#each d.sessions as s (s.id)}<li class="flex flex-wrap items-center justify-between gap-2 py-2"><span>{s.scheduled_at ? dateTimeId(s.scheduled_at) : "Menunggu jadwal"}{#if s.status === "DONE" && s.notes}<span class="block text-xs text-slate-600">Ringkasan: {s.notes}</span>{/if}</span><StatusBadge value={s.status} /></li>{:else}<li class="py-2 text-slate-500">Tidak ada sesi yang dibagikan.</li>{/each}</ul></section>
	{/snippet}
</QueryView>
