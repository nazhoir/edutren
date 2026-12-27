<script lang="ts">
// Live e-vote results panel wired to `GET /api/v1/evote/elections/{id}/results`.
import { session } from "#lib";
import type { Row } from "../../../shared/core/index";
import { Banner, Button } from "../../../shared/ui/index";

interface ResultRow {
	candidate_ref: string;
	votes: number;
}

const { row }: { code: string; viewKey: string; row: Row } = $props();

const electionId = $derived(String(row.id ?? ""));
let results = $state<ResultRow[]>([]);
let loading = $state(true);
let error = $state<string | null>(null);
let loadSeq = 0;

const countOf = (r: ResultRow) => Number(r.votes ?? 0);
const labelOf = (r: ResultRow) => String(r.candidate_ref || "Kandidat");
const totalVotes = $derived(results.reduce((s, r) => s + countOf(r), 0));

const sealed = $derived(row.status !== "CLOSED" && row.status !== "PUBLISHED");

async function load() {
	if (!electionId || sealed) return;
	const seq = ++loadSeq;
	loading = true;
	error = null;
	try {
		const res = await session.client.apiList<{ data?: ResultRow[] }>(
			`/evote/elections/${encodeURIComponent(electionId)}/results`,
		);
		if (seq !== loadSeq) return;
		results = Array.isArray(res?.data) ? res.data : [];
	} catch (e) {
		if (seq !== loadSeq) return;
		results = [];
		error = e instanceof Error ? e.message : "Hasil pemilihan belum tersedia.";
	} finally {
		if (seq === loadSeq) loading = false;
	}
}

$effect(() => {
	void electionId;
	void sealed;
	void load();
});
</script>

<section class="space-y-3 rounded-xl border border-slate-200 bg-white p-4">
	<div class="flex flex-wrap items-center justify-between gap-2">
		<div>
			<h2 class="text-base font-semibold text-slate-900">Hasil pemilihan</h2>
			<p class="text-xs text-slate-600">{sealed ? "Suara baru dihitung setelah pemilihan ditutup." : "Suara sah per kandidat."}</p>
		</div>
		<div class="flex items-center gap-2">
			{#if !sealed}<Button size="sm" variant="secondary" icon="refresh" onclick={() => void load()}>Muat ulang</Button>{/if}
		</div>
	</div>
	{#if sealed}
		<!-- Nothing to read yet; the line above says when. -->
	{:else if error}
		<Banner tone="info">{error}</Banner>
	{:else if loading}
		<p class="text-xs text-slate-500">Memuat hasil…</p>
	{:else if results.length === 0}
		<p class="text-xs text-slate-500">Belum ada suara yang tercatat.</p>
	{:else}
		<ul class="space-y-2">
			{#each results as r, i (labelOf(r) + i)}
				{@const pct = totalVotes > 0 ? Math.round((countOf(r) / totalVotes) * 100) : 0}
				<li>
					<div class="flex justify-between text-xs font-medium text-slate-800">
						<span>{labelOf(r)}</span>
						<span>{countOf(r)} suara ({pct}%)</span>
					</div>
					<div class="mt-1 h-2.5 overflow-hidden rounded-full bg-slate-100">
						<div class="h-full rounded-full bg-teal-600" style:width="{pct}%"></div>
					</div>
				</li>
			{/each}
		</ul>
		<p class="text-xs text-slate-500">Total suara masuk: {totalVotes}</p>
	{/if}
</section>
