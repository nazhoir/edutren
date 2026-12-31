<script lang="ts">
// The ballot of a student: the candidates, one choice, and a confirmation. Once the results are
// announced the same dialog shows them.
import { session } from "#lib";
import type { Row } from "../../shared/core/index";
import { Banner, Button, confirmDialog, Dialog } from "../../shared/ui/index";

const { row, onClose, onDone }: { row: Row; onClose: () => void; onDone: (message: string) => void } = $props();

interface Candidate {
	id: string;
	position: number;
	name: string;
	description: string | null;
}

const candidates = $derived((row.candidates ?? []) as Candidate[]);
const results = $derived((row.results ?? null) as { name: string; votes: number }[] | null);
const total = $derived((results ?? []).reduce((sum, { votes }) => sum + votes, 0));
let picked = $state<string | null>(null);
let busy = $state(false);
let error = $state<string | null>(null);

async function vote() {
	const choice = candidates.find(({ id }) => id === picked);
	if (!choice) {
		error = "Pilih satu calon dulu.";
		return;
	}
	if (
		!(await confirmDialog({
			title: `Pilih ${choice.name}?`,
			message: "Suara Anda rahasia dan tidak bisa diubah setelah dikirim.",
			confirmLabel: "Kirim suara",
			tone: "primary",
		}))
	)
		return;
	busy = true;
	error = null;
	try {
		await session.client.apiWrite(
			`/portal/evote/elections/${encodeURIComponent(String(row.id))}/ballots`,
			{ method: "POST", body: JSON.stringify({ candidate_ref: choice.id }) },
		);
		onDone("Suara Anda sudah masuk. Terima kasih sudah memilih.");
	} catch (e) {
		error = e instanceof Error ? e.message : "Suara gagal dikirim.";
	} finally {
		busy = false;
	}
}
</script>

<Dialog open title={String(row.title)} onClose={() => { if (!busy) onClose(); }}>
	{#if error}<div class="mb-3"><Banner tone="danger">{error}</Banner></div>{/if}
	{#if results}
		<ul class="space-y-3">
			{#each results as one (one.name)}
				{@const share = total ? Math.round((one.votes / total) * 100) : 0}
				<li>
					<div class="flex justify-between gap-3 text-sm text-slate-800"><span class="font-medium">{one.name}</span><span class="tabular-nums">{one.votes} suara ({share}%)</span></div>
					<div class="mt-1 h-2.5 overflow-hidden rounded-full bg-slate-100"><div class="h-full rounded-full bg-teal-600" style:width="{share}%"></div></div>
				</li>
			{/each}
		</ul>
	{:else}
		<fieldset class="space-y-2" disabled={busy}>
			<legend class="mb-2 text-sm text-slate-700">Pilih satu calon. Suara Anda rahasia.</legend>
			{#each candidates as one (one.id)}
				<label class="flex cursor-pointer gap-3 rounded-lg border px-4 py-3 {picked === one.id ? 'border-teal-700 bg-teal-50' : 'border-slate-200 bg-white hover:bg-slate-50'}">
					<input type="radio" name="candidate" class="mt-1 size-4 accent-teal-700" value={one.id} bind:group={picked} />
					<span class="min-w-0">
						<span class="block font-medium text-slate-900">{one.position}. {one.name}</span>
						{#if one.description}<span class="mt-0.5 block text-sm whitespace-pre-line text-slate-700">{one.description}</span>{/if}
					</span>
				</label>
			{/each}
		</fieldset>
	{/if}
	{#snippet footer()}
		<Button disabled={busy} onclick={onClose}>Tutup</Button>
		{#if !results}<Button variant="primary" loading={busy} onclick={() => void vote()}>Pilih calon ini</Button>{/if}
	{/snippet}
</Dialog>
