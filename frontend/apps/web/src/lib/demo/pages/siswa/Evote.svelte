<script lang="ts">
	import { dateTimeId } from "../../core/format";
	import { db } from "../../data/db.svelte";
	import { createQuery } from "../../state/query.svelte";
	import Button from "../../ui/Button.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";

	const query = createQuery(() => db.where("saf_evote_elections", (e) => e.status !== "DRAFT").sort((a, b) => String(b.starts_at).localeCompare(String(a.starts_at))));
	const roll = (id: string) => db.first("saf_evote_voter_roll", (v) => v.election_id === id && v.student_id === db.persona.studentId);
</script>

<PageHeader title="E-Vote" description="Satu suara per pemilih; pilihan Anda rahasia." icon="vote" crumbs={[{ label: "Beranda", href: "/demo/student" }, { label: "E-Vote" }]} />
<QueryView {query} skeleton="list" emptyTitle="Tidak ada pemilihan" emptyDescription="Pemilihan yang dibuka panitia akan tampil di sini.">
	{#snippet children(rows)}
		<ul class="space-y-2">
			{#each rows as e (e.id)}
				{@const r = roll(e.id)}
				<li class="flex flex-wrap items-center gap-3 rounded-lg border border-slate-200 bg-white p-4">
					<div class="min-w-0 flex-1"><p class="font-semibold">{e.title}</p><p class="text-sm text-slate-600">{dateTimeId(e.starts_at)} – {dateTimeId(e.ends_at)}</p></div>
					<StatusBadge value={e.status} />
					{#if !r}<span class="text-xs text-slate-500">Anda tidak terdaftar sebagai pemilih</span>{:else if r.has_voted}<span class="text-xs font-medium text-emerald-700">Sudah memilih ✓</span>{/if}
					<Button variant={e.status === "OPEN" && r && !r.has_voted ? "primary" : "secondary"} href="/demo/student/evote/{e.id}">{e.status === "OPEN" && r && !r.has_voted ? "Pilih sekarang" : "Lihat"}</Button>
				</li>
			{/each}
		</ul>
	{/snippet}
</QueryView>
