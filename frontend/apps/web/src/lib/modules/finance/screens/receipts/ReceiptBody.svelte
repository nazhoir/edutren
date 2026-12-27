<script lang="ts">
// What the receipt of a bill payment says. The order follows the receipts of the Edutren
// website: title and number, two columns of facts, the items, then the totals.
import QrCode from "../../../../shared/ui/QrCode.svelte";
import {
	isRoll,
	type PaymentReceipt,
	paymentReceiptText,
	type ReceiptPaper,
} from "../../../../app/invoiceReceipt";

const {
	receipt,
	paper,
	branded,
}: {
	receipt: PaymentReceipt;
	paper: ReceiptPaper;
	/** The sheet already names the school in its letterhead. */
	branded: boolean;
} = $props();

const text = $derived(paymentReceiptText(receipt));
const roll = $derived(isRoll(paper));
const verifyUrl = $derived(
	receipt.verify_url ?? `${location.origin}/verify/${receipt.id}`,
);
</script>

{#snippet pairs(rows: { label: string; value: string }[])}
	{#each rows as fact (fact.label)}
		<div class="pair"><dt>{fact.label}</dt><dd>{fact.value}</dd></div>
	{/each}
{/snippet}

{#snippet totals()}
	<div class="pair"><dt>Total tagihan</dt><dd>{text.total}</dd></div>
	{#if text.paidBefore}
		<div class="pair"><dt>Dibayar sebelumnya</dt><dd>{text.paidBefore}</dd></div>
	{/if}
	<div class="pair paid"><dt>Dibayar sekarang</dt><dd>{text.paid}</dd></div>
	<div class="pair"><dt>Sisa tagihan</dt><dd>{text.remaining}</dd></div>
{/snippet}

{#if roll}
	<div class="roll">
		<header>
			<strong>{receipt.issuer_name}</strong>
			<span>Kuitansi {receipt.receipt_number}</span>
		</header>
		<dl class="block">{@render pairs(text.payer)}{@render pairs(text.payment)}</dl>
		<dl class="block">
			{#each text.items as item, i (i)}
				<div class="pair"><dt>{item.label}</dt><dd>{item.amount}</dd></div>
			{/each}
		</dl>
		<dl class="block">{@render totals()}</dl>
		<p class="block words">{text.words}</p>
		{#if text.credited}<p class="note">{text.credited}</p>{/if}
		<div class="block check">
			<div class="qr"><QrCode value={verifyUrl} label="Kode QR untuk memeriksa kuitansi" /></div>
			<p>Pindai untuk memeriksa keaslian kuitansi.</p>
		</div>
	</div>
{:else}
	<div class="sheet-receipt" class:small={paper === "A5"}>
		<header>
			{#if !branded}<strong class="issuer">{receipt.issuer_name}</strong>{/if}
			<div class="title">
				<h1>Kuitansi</h1>
				<span class="number">{receipt.receipt_number}</span>
			</div>
		</header>
		<div class="columns">
			<dl>{@render pairs(text.payer)}</dl>
			<dl>{@render pairs(text.payment)}</dl>
		</div>
		<table>
			<thead><tr><th>Uraian</th><th class="amount">Jumlah</th></tr></thead>
			<tbody>
				{#each text.items as item, i (i)}
					<tr><td>{item.label}</td><td class="amount">{item.amount}</td></tr>
				{/each}
			</tbody>
		</table>
		<dl class="totals">{@render totals()}</dl>
		<p class="words"><span>Terbilang:</span> {text.words}</p>
		{#if text.credited}<p class="note">{text.credited}</p>{/if}
		<div class="check">
			<div class="qr"><QrCode value={verifyUrl} label="Kode QR untuk memeriksa kuitansi" /></div>
			<div>
				<p>Kuitansi ini dibuat otomatis oleh sistem dan sah tanpa tanda tangan.</p>
				<p>Pindai kode QR untuk memeriksa keasliannya, atau masukkan kode dokumen <span class="code">{receipt.id}</span> di halaman verifikasi.</p>
			</div>
		</div>
	</div>
{/if}

<style>
	dl,
	dd,
	h1,
	p {
		margin: 0;
	}
	.pair {
		display: flex;
		justify-content: space-between;
		gap: 3mm;
	}
	dt {
		flex: none;
		max-width: 60%;
	}
	dd {
		text-align: right;
		font-variant-numeric: tabular-nums;
	}
	.paid {
		font-size: 1.15em;
		font-weight: 700;
	}
	.note {
		margin-top: 2mm;
		padding: 1.5mm;
		border: 0.4mm solid #000;
		font-weight: 700;
	}
	.qr {
		flex: none;
	}

	.roll header {
		display: flex;
		flex-direction: column;
		text-align: center;
	}
	.roll header strong {
		font-size: 1.2em;
	}
	.roll .block {
		margin-top: 2mm;
		padding-top: 2mm;
		border-top: 0.3mm dashed #000;
	}
	.roll .words {
		text-align: center;
	}
	.roll .check {
		text-align: center;
	}
	.roll .qr {
		width: 26mm;
		margin: 0 auto 1mm;
	}

	.sheet-receipt header {
		display: flex;
		align-items: baseline;
		justify-content: space-between;
		gap: 6mm;
		padding-bottom: 3mm;
		border-bottom: 0.2mm solid #cbd5e1;
	}
	.issuer {
		font-size: 1.2em;
	}
	.title {
		flex: 1;
		display: flex;
		align-items: baseline;
		justify-content: space-between;
		gap: 6mm;
	}
	.issuer + .title {
		flex: none;
		flex-direction: column;
		align-items: flex-end;
		gap: 0;
	}
	h1 {
		font-size: 1.7em;
		font-weight: 700;
		line-height: 1.2;
	}
	.number {
		font-variant-numeric: tabular-nums;
		white-space: nowrap;
	}
	.columns {
		display: grid;
		grid-template-columns: 1fr 1fr;
		gap: 10mm;
		margin-top: 4mm;
	}
	.small .columns {
		gap: 6mm;
	}
	.columns .pair {
		padding: 0.6mm 0;
	}
	.columns dt {
		color: #475569;
	}
	.columns dd {
		font-weight: 600;
	}
	table {
		margin-top: 5mm;
	}
	th,
	td {
		padding: 1.6mm 0;
		text-align: left;
		vertical-align: top;
		border-bottom: 0.2mm solid #cbd5e1;
	}
	th {
		font-weight: 600;
		border-bottom-color: #475569;
	}
	th.amount,
	td.amount {
		padding-left: 6mm;
		text-align: right;
		white-space: nowrap;
		font-variant-numeric: tabular-nums;
	}
	.totals {
		width: 60%;
		margin: 4mm 0 0 auto;
	}
	.totals .pair {
		padding: 0.6mm 0;
	}
	.totals .paid {
		margin-top: 1mm;
		padding-top: 1.6mm;
		border-top: 0.6mm solid var(--color-teal-700);
	}
	.sheet-receipt .words {
		margin-top: 4mm;
		padding: 2mm 3mm;
		background: #f1f5f9;
		print-color-adjust: exact;
		font-weight: 600;
	}
	.words span {
		font-weight: 400;
	}
	.sheet-receipt .check {
		display: flex;
		align-items: center;
		gap: 5mm;
		margin-top: 6mm;
		font-size: 0.85em;
		color: #334155;
		break-inside: avoid;
	}
	.sheet-receipt .qr {
		width: 26mm;
	}
	.small .qr {
		width: 22mm;
	}
	.check p + p {
		margin-top: 1mm;
	}
	.code {
		font-family: ui-monospace, monospace;
		font-size: 0.95em;
	}
</style>
