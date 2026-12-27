<script lang="ts">
// The first step of a cashier's day: which outlet, and how much change is in the drawer.
import { session } from "#lib";
import { controlClass } from "../../../../shared/ui/form/control";
import MoneyInput from "../../../../shared/ui/form/MoneyInput.svelte";
import { Banner, Button } from "../../../../shared/ui/index";

const {
	outlets,
	onOpened,
}: { outlets: { id: string; name: string }[]; onOpened: () => void } = $props();

let chosen = $state("");
const outletId = $derived(
	outlets.some((outlet) => outlet.id === chosen)
		? chosen
		: (outlets[0]?.id ?? ""),
);
let opening = $state<number | null>(null);
let busy = $state(false);
let error = $state<string | null>(null);

async function open(event: SubmitEvent) {
	event.preventDefault();
	busy = true;
	error = null;
	try {
		await session.client.apiWrite("/pos/shifts", {
			method: "POST",
			body: JSON.stringify({
				outlet_id: outletId,
				opening_cash_minor: opening ?? 0,
			}),
		});
		onOpened();
	} catch (e) {
		error = e instanceof Error ? e.message : "Shift gagal dibuka.";
	} finally {
		busy = false;
	}
}
</script>

<form onsubmit={open} novalidate class="max-w-md space-y-4 rounded-xl border border-slate-200 bg-white p-5">
	<div>
		<h2 class="text-base font-semibold text-slate-900">Buka shift untuk mulai berjualan</h2>
		<p class="mt-1 text-sm text-slate-600">Penjualan Anda dihitung dari sini sampai shift ditutup.</p>
	</div>
	{#if error}<Banner tone="danger">{error}</Banner>{/if}
	{#if outlets.length > 1}
		<label class="block text-sm">
			<span class="mb-1 block font-medium text-slate-700">Outlet</span>
			<select class={controlClass} value={outletId} onchange={(event) => (chosen = event.currentTarget.value)}>
				{#each outlets as outlet (outlet.id)}<option value={outlet.id}>{outlet.name}</option>{/each}
			</select>
		</label>
	{:else}
		<p class="text-sm text-slate-700">Outlet: <strong class="text-slate-900">{outlets[0]?.name}</strong></p>
	{/if}
	<div>
		<label class="mb-1 block text-sm font-medium text-slate-700" for="shift-opening">Kas awal</label>
		<MoneyInput id="shift-opening" value={opening} onChange={(minor) => (opening = minor)} describedBy="shift-opening-note" />
		<p id="shift-opening-note" class="mt-1 text-sm text-slate-600">Uang kembalian yang sudah ada di laci. Kosongkan bila tidak ada.</p>
	</div>
	<Button type="submit" variant="primary" full loading={busy}>Buka shift</Button>
</form>
