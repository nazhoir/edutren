<script lang="ts">
// Names the owner of goods that were sold before anyone filled that in; the debt then moves to them.
import { session } from "#lib";
import type { Row } from "../../../../shared/core/types";
import { Banner, Button, Dialog } from "../../../../shared/ui/index";
import type { SoldGoods } from "../../../../app/consignment";
import EntityPicker from "../../../../app/EntityPicker.svelte";

const {
	item,
	onClose,
	onSaved,
}: {
	item: SoldGoods;
	onClose: () => void;
	onSaved: (message: string) => void;
} = $props();

let consignor = $state<string | null>(null);
let busy = $state(false);
let error = $state<string | null>(null);

async function save(event: SubmitEvent) {
	event.preventDefault();
	if (!consignor) {
		error = "Pilih penitipnya dulu.";
		document.getElementById("consignor")?.focus();
		return;
	}
	busy = true;
	error = null;
	try {
		// The server wants the whole product; what is not sent back would be emptied.
		const { data: product } = await session.client.apiGet<{ data: Row }>(
			"/api/v1/pos/products",
			item.product_id,
		);
		await session.client.apiWrite(`/pos/products/${item.product_id}`, {
			method: "PATCH",
			body: JSON.stringify({
				outlet_id: product.outlet_id,
				sku: product.sku,
				name: product.name,
				price_minor: product.price_minor,
				category_id: product.category_id,
				barcode: product.barcode,
				consignor_id: consignor,
			}),
		});
		onSaved(`Penitip ${item.product_name} tersimpan.`);
	} catch (e) {
		error = e instanceof Error ? e.message : "Penitip gagal disimpan.";
	} finally {
		busy = false;
	}
}
</script>

<Dialog
	open
	title="Isi penitip"
	description="Pemilik {item.product_name}. Penjualan berikutnya juga dibayar ke penitip ini."
	{onClose}
>
	<form id="set-consignor" onsubmit={save} class="space-y-4">
		{#if error}<Banner tone="danger">{error}</Banner>{/if}
		<div>
			<label class="mb-1 block text-sm font-medium text-slate-700" for="consignor">Penitip</label>
			<EntityPicker id="consignor" table="pos_suppliers" value={consignor} placeholder="Cari nama penitip…" onChange={(value) => (consignor = value)} />
			<p class="mt-1.5 text-sm text-slate-600">Belum ada di daftar? Tambahkan dulu di menu Pemasok.</p>
		</div>
	</form>
	{#snippet footer()}
		<Button onclick={onClose} disabled={busy}>Batal</Button>
		<Button variant="primary" loading={busy} onclick={() => (document.getElementById("set-consignor") as HTMLFormElement | null)?.requestSubmit()}>Simpan penitip</Button>
	{/snippet}
</Dialog>
