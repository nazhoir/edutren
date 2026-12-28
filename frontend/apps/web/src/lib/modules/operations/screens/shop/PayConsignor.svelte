<script lang="ts">
// Settles everything owed to one consignor. The amount is what the screen showed; when a sale came
// in since, the server refuses and the screen is read again.
import { session } from "#lib";
import { isoDate, rupiah } from "../../../../shared/core/format";
import { controlClass } from "../../../../shared/ui/form/control";
import { Banner, Button, Dialog } from "../../../../shared/ui/index";
import type { ConsignorDue } from "../../../../app/consignment";

const {
	due,
	onClose,
	onChanged,
	onPaid,
}: {
	due: ConsignorDue & { supplier_id: string };
	onClose: () => void;
	/** The amount is out of date. */
	onChanged: () => void;
	onPaid: (message: string) => void;
} = $props();

const today = isoDate(new Date());
let paidOn = $state(today);
let note = $state("");
let busy = $state(false);
let error = $state<string | null>(null);
let outdated = $state(false);

async function pay(event: SubmitEvent) {
	event.preventDefault();
	busy = true;
	error = null;
	try {
		await session.client.apiWrite("/pos/consignment-payouts", {
			method: "POST",
			body: JSON.stringify({
				supplier_id: due.supplier_id,
				expected_minor: due.total_minor,
				paid_on: paidOn || today,
				note: note.trim() || undefined,
			}),
		});
		onPaid(
			`Pembayaran ${rupiah(due.total_minor)} ke ${due.supplier_name} tercatat.`,
		);
	} catch (e) {
		error = e instanceof Error ? e.message : "Pembayaran gagal dicatat.";
		outdated =
			(e as { body?: { code?: string } } | null)?.body?.code ===
			"POS_CONSIGNMENT_CHANGED";
	} finally {
		busy = false;
	}
}
</script>

<Dialog
	open
	title="Bayar {due.supplier_name}"
	description="Serahkan uangnya, lalu catat di sini. Semua barang yang belum dibayar ikut dilunasi."
	{onClose}
>
	<form id="pay-consignor" onsubmit={pay} class="space-y-4">
		{#if error}<Banner tone="danger">{error}</Banner>{/if}
		<p class="flex items-baseline justify-between gap-3 text-sm text-slate-700">
			Uang yang diserahkan
			<strong class="text-xl text-slate-900 tabular-nums">{rupiah(due.total_minor)}</strong>
		</p>
		<div>
			<label class="mb-1 block text-sm font-medium text-slate-700" for="payout-date">Tanggal bayar</label>
			<input id="payout-date" class={controlClass} type="date" max={today} required bind:value={paidOn} />
		</div>
		<div>
			<label class="mb-1 block text-sm font-medium text-slate-700" for="payout-note">Catatan (opsional)</label>
			<textarea id="payout-note" rows="2" maxlength="500" class={controlClass} placeholder="Contoh: diterima oleh Bu Ani" bind:value={note}></textarea>
		</div>
		<p class="text-sm text-slate-600">Uang ini di luar laci kasir. Bila diambil dari laci, tulis sebagai sebab selisih saat shift ditutup.</p>
	</form>
	{#snippet footer()}
		<Button onclick={onClose} disabled={busy}>Batal</Button>
		{#if outdated}
			<Button variant="primary" onclick={onChanged}>Muat ulang jumlahnya</Button>
		{:else}
			<Button variant="primary" loading={busy} onclick={() => (document.getElementById("pay-consignor") as HTMLFormElement | null)?.requestSubmit()}>Catat pembayaran</Button>
		{/if}
	{/snippet}
</Dialog>
