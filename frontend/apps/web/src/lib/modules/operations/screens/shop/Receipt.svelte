<script lang="ts">
// The receipt of one sale, shown as it comes out of the printer.
import { onMount } from "svelte";
import { session } from "#lib";
import PrintSheet from "../../../../print/PrintSheet.svelte";
import { Banner, Button, Dialog } from "../../../../shared/ui/index";
import type { ActionPanelProps } from "../../../../app/actions";
import {
	ROLLS,
	type Roll,
	receiptLayout,
	receiptText,
	rollFrom,
	type SaleDetail,
} from "../../../finance/receipt";

const { row, onClose }: ActionPanelProps = $props();

/** The printer stays the same, so the paper is asked for once per device. */
const STORED = "edutren.receipt-roll";

let sale = $state<SaleDetail | null>(null);
let roll = $state<Roll>(58);
let error = $state<string | null>(null);

const text = $derived(sale ? receiptText(sale) : null);

async function load() {
	error = null;
	try {
		const body = await session.client.apiGet<{ data: SaleDetail }>(
			"/api/v1/pos",
			String(row.id),
		);
		sale = body.data;
	} catch (e) {
		error = e instanceof Error ? e.message : "Data penjualan gagal dimuat.";
	}
}

function pick(width: Roll) {
	roll = width;
	try {
		localStorage.setItem(STORED, String(width));
	} catch {
		// Private windows refuse storage; the choice then holds for this receipt only.
	}
}

onMount(() => {
	try {
		roll = rollFrom(localStorage.getItem(STORED));
	} catch {
		// The narrow roll stays selected.
	}
	void load();
});
</script>

<Dialog
	open
	title="Cetak struk"
	description="Pilih lebar kertas sesuai printer struk Anda. Pilihannya diingat di perangkat ini."
	{onClose}
>
	{#if error}
		<Banner tone="danger" title="Struk belum bisa ditampilkan">
			{error}
			{#snippet actions()}<Button onclick={() => void load()}>Coba lagi</Button>{/snippet}
		</Banner>
	{:else if !sale || !text}
		<p class="py-10 text-center text-sm text-slate-600" role="status">Memuat struk…</p>
	{:else}
		<div class="space-y-4">
			<fieldset>
				<legend class="mb-1 text-sm font-medium text-slate-700">Lebar kertas</legend>
				<div class="flex gap-6">
					{#each ROLLS as width (width)}
						<label class="flex min-h-11 cursor-pointer items-center gap-2 text-sm text-slate-900">
							<input type="radio" name="receipt-roll" class="size-5 cursor-pointer accent-teal-700" checked={roll === width} onchange={() => pick(width)} />
							{width} mm
						</label>
					{/each}
				</div>
			</fieldset>
			<PrintSheet layout={receiptLayout(roll)} letterhead={false} fitHeight label="Struk {sale.sale_number}">
				<div class="receipt">
					<header>
						<strong>{session.activeContext?.workspace_name ?? ""}</strong>
						{#if sale.outlet_name}<span>{sale.outlet_name}</span>{/if}
						{#if sale.outlet_location}<span>{sale.outlet_location}</span>{/if}
					</header>
					{#if text.voided}<div class="void">{text.voided}</div>{/if}
					<div class="block">
						{#each text.facts as fact (fact.label)}
							<div class="pair"><span>{fact.label}</span><span class="value">{fact.value}</span></div>
						{/each}
					</div>
					<div class="block">
						{#each text.lines as line, i (i)}
							<div class="line">
								<div>{line.name}</div>
								<div class="pair"><span>{line.count}</span><span class="value">{line.amount}</span></div>
							</div>
						{/each}
					</div>
					<div class="block">
						<div class="pair total"><span>Total</span><span class="value">{text.total}</span></div>
						<div class="pair"><span>Dibayar dengan</span><span class="value">{text.paidWith}</span></div>
						{#if text.cash}
							<div class="pair"><span>Uang diterima</span><span class="value">{text.cash.received}</span></div>
							<div class="pair"><span>Kembalian</span><span class="value">{text.cash.change}</span></div>
						{/if}
					</div>
					{#if !text.voided}<div class="thanks">Terima kasih.</div>{/if}
				</div>
			</PrintSheet>
		</div>
	{/if}
	{#snippet footer()}
		<Button onclick={onClose}>Tutup</Button>
		{#if sale}<Button variant="primary" icon="printer" onclick={() => window.print()}>Cetak struk</Button>{/if}
	{/snippet}
</Dialog>

<style>
	header {
		display: flex;
		flex-direction: column;
		text-align: center;
	}
	header strong {
		font-size: 1.2em;
	}
	.block {
		margin-top: 2mm;
		padding-top: 2mm;
		border-top: 0.3mm dashed #000;
	}
	.pair {
		display: flex;
		justify-content: space-between;
		gap: 3mm;
	}
	.value {
		text-align: right;
		font-variant-numeric: tabular-nums;
	}
	.line + .line {
		margin-top: 1mm;
	}
	.total {
		font-size: 1.2em;
		font-weight: 700;
	}
	.void {
		margin-top: 2mm;
		padding: 1mm;
		border: 0.5mm solid #000;
		text-align: center;
		font-weight: 700;
	}
	.thanks {
		margin-top: 3mm;
		text-align: center;
	}
</style>
