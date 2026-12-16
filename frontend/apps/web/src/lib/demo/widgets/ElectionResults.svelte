<script lang="ts">
	import type { Row } from "../core/types";
	import { db } from "../data/db.svelte";
	import Banner from "../ui/Banner.svelte";
	import BarChart from "../ui/BarChart.svelte";
	import Progress from "../ui/Progress.svelte";

	interface Props {
		election: Row;
		/** Admin boleh melihat perolehan sementara; portal hanya setelah diumumkan. */
		audience?: "admin" | "portal";
	}

	const { election, audience = "admin" }: Props = $props();
	const roll = $derived(db.where("saf_evote_voter_roll", (v) => v.election_id === election.id));
	const voted = $derived(roll.filter((v) => v.has_voted).length);
	const ballots = $derived(db.where("saf_evote_ballots", (b) => b.election_id === election.id));
	const tally = $derived([...new Set(ballots.map((b) => String(b.candidate_ref)))].map((c) => ({ label: c, value: ballots.filter((b) => b.candidate_ref === c).length })).sort((a, b) => b.value - a.value));
	const visible = $derived(audience === "admin" ? election.status !== "DRAFT" : election.status === "PUBLISHED");
</script>

<div class="space-y-4">
	<section class="rounded-lg border border-slate-200 bg-white p-4">
		<Progress value={voted} max={roll.length || 1} label="Partisipasi {voted}/{roll.length} pemilih" showValue />
	</section>
	{#if !visible}
		<Banner tone="info">Hasil diumumkan setelah pemungutan ditutup dan panitia menekan Umumkan hasil.</Banner>
	{:else if ballots.length === 0}
		<Banner tone="info">Belum ada suara masuk.</Banner>
	{:else}
		<section class="rounded-lg border border-slate-200 bg-white p-4">
			<h3 class="mb-3 text-sm font-semibold">{election.status === "OPEN" ? "Perolehan sementara (hanya panitia)" : "Hasil akhir"}</h3>
			<BarChart title="Perolehan suara" data={tally} horizontal />
			<p class="mt-3 text-xs text-slate-500">Suara anonim: surat suara tidak menyimpan identitas pemilih; DPT hanya menandai sudah memilih.</p>
		</section>
	{/if}
</div>
