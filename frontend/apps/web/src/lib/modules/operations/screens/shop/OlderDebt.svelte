<script lang="ts">
// What the shop still owes for goods sold before it kept track of their consignor. Those sales do
// not say which product was sold, so the manager enters what is left to pay.
import { session } from "#lib";
import { rupiah } from "../../../../shared/core/format";
import type { Row } from "../../../../shared/core/types";
import { controlClass } from "../../../../shared/ui/form/control";
import MoneyInput from "../../../../shared/ui/form/MoneyInput.svelte";
import { Banner, Button, Dialog } from "../../../../shared/ui/index";
import { attemptKeys } from "../../../../app/data/attempt";
import EntityPicker from "../../../../app/data/EntityPicker.svelte";

const {
	onClose,
	onSaved,
}: { onClose: () => void; onSaved: (message: string) => void } = $props();

let product = $state<Row | null>(null);
let consignor = $state<string | null>(null);
let quantity = $state<number | null>(null);
let cost = $state<number | null>(null);
let busy = $state(false);
let error = $state<string | null>(null);
let problems = $state<Record<string, string>>({});

const keyFor = attemptKeys();
const total = $derived((quantity ?? 0) * (cost ?? 0));

function pick(row: Row | null) {
	product = row;
	problems = {};
	if (!row) return;
	// Both follow the product, so nothing of a product picked before it stays behind.
	consignor = row.consignor_id ? String(row.consignor_id) : null;
	cost = Number(row.cost_minor) || null;
}

function check(): Record<string, string> {
	const found: Record<string, string> = {};
	if (!product) found.product = "Pilih barangnya.";
	else if (!product.is_consignment)
		found.product =
			"Barang ini bukan titipan. Tandai dulu sebagai Barang titipan di menu Produk & harga.";
	if (!consignor) found.consignor = "Pilih penitipnya.";
	if (!quantity || quantity < 1 || !Number.isInteger(quantity))
		found.quantity = "Isi jumlah yang terjual, mulai dari 1.";
	if (!cost) found.cost = "Isi harga pokoknya.";
	return found;
}

async function save(event: SubmitEvent) {
	event.preventDefault();
	problems = check();
	const first = Object.keys(problems)[0];
	if (first) {
		document.getElementById(`older-${first}`)?.focus();
		return;
	}
	busy = true;
	error = null;
	try {
		const body = JSON.stringify({
			product_id: product?.id,
			supplier_id: consignor,
			quantity,
			cost_minor: cost,
		});
		await session.client.apiWrite("/pos/consignment/entries", {
			method: "POST",
			headers: { "idempotency-key": keyFor(body) },
			body,
		});
		onSaved(`Utang lama ${product?.name}, ${rupiah(total)}, tercatat.`);
	} catch (e) {
		error = e instanceof Error ? e.message : "Utang lama gagal dicatat.";
	} finally {
		busy = false;
	}
}
</script>

{#snippet problem(name: string)}
	{#if problems[name]}<p id="older-{name}-error" class="mt-1 text-sm text-rose-700">{problems[name]}</p>{/if}
{/snippet}

<Dialog
	open
	title="Catat utang lama"
	description="Untuk barang titipan yang terjual sebelum utangnya dihitung otomatis dan belum dibayar ke penitipnya."
	{onClose}
>
	<form id="older-debt" onsubmit={save} novalidate class="space-y-4">
		{#if error}<Banner tone="danger">{error}</Banner>{/if}
		<div>
			<label class="mb-1 block text-sm font-medium text-slate-700" for="older-product">Barang</label>
			<EntityPicker id="older-product" table="pos_products" value={product?.id ?? null} placeholder="Cari nama barang…" onChange={() => {}} onPick={pick} invalid={Boolean(problems.product)} describedBy={problems.product ? "older-product-error" : undefined} />
			{@render problem("product")}
		</div>
		<div>
			<label class="mb-1 block text-sm font-medium text-slate-700" for="older-consignor">Penitip</label>
			<EntityPicker
				id="older-consignor"
				table="pos_suppliers"
				value={consignor}
				placeholder="Cari nama penitip…"
				onChange={(value) => {
					consignor = value;
					problems = {};
				}}
				invalid={Boolean(problems.consignor)}
				describedBy={problems.consignor ? "older-consignor-error" : undefined}
			/>
			{@render problem("consignor")}
		</div>
		<div class="grid gap-4 sm:grid-cols-2">
			<div>
				<label class="mb-1 block text-sm font-medium text-slate-700" for="older-quantity">Jumlah terjual</label>
				<input id="older-quantity" class={controlClass} type="number" inputmode="numeric" min="1" step="1" bind:value={quantity} oninput={() => (problems = {})} aria-invalid={problems.quantity ? "true" : undefined} aria-describedby={problems.quantity ? "older-quantity-error" : undefined} />
				{@render problem("quantity")}
			</div>
			<div>
				<label class="mb-1 block text-sm font-medium text-slate-700" for="older-cost">Harga pokok satuan</label>
				<MoneyInput
					id="older-cost"
					value={cost}
					onChange={(minor) => {
						cost = minor;
						problems = {};
					}}
					invalid={Boolean(problems.cost)}
					describedBy={problems.cost ? "older-cost-error" : undefined}
				/>
				{@render problem("cost")}
			</div>
		</div>
		<p class="flex items-baseline justify-between gap-3 border-t border-slate-200 pt-3 text-sm text-slate-700" aria-live="polite">
			Utang yang dicatat
			<strong class="text-xl text-slate-900 tabular-nums">{rupiah(total)}</strong>
		</p>
		<p class="text-sm text-slate-600">Nilainya masuk jurnal sebagai harga pokok dan utang. Bila utang ini sudah pernah dijurnal manual, balik dulu jurnal itu agar tidak terhitung dua kali.</p>
	</form>
	{#snippet footer()}
		<Button onclick={onClose} disabled={busy}>Batal</Button>
		<Button variant="primary" loading={busy} onclick={() => (document.getElementById("older-debt") as HTMLFormElement | null)?.requestSubmit()}>Catat utang</Button>
	{/snippet}
</Dialog>
