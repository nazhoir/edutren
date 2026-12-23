<script lang="ts">
import type { ReceiptVerifyResult } from "../../../../lib/public";
import { dateTimeShortId, rupiah } from "../../../../lib/shared/core/format";
import { enumLabel } from "../../../../lib/shared/core/labels";
import Icon from "../../../../lib/shared/ui/Icon.svelte";

const { receipt }: { receipt: ReceiptVerifyResult } = $props();

const rows = $derived(
	[
		["Nomor kuitansi", receipt.receipt_number],
		["Penerbit", receipt.issuer_name],
		["Tanggal bayar", dateTimeShortId(receipt.paid_at)],
		["Metode", enumLabel(receipt.channel)],
		["Jumlah dibayar", rupiah(receipt.amount_minor)],
		[
			"Sisa tagihan setelah pembayaran ini",
			receipt.remaining_minor ? rupiah(receipt.remaining_minor) : "Lunas",
		],
		["Untuk", receipt.invoice_title],
		["Nomor tagihan", receipt.invoice_number],
		["Diterima dari", receipt.payer_masked],
	].filter(([, value]) => value) as [string, string][],
);
</script>

<svelte:head>
	<title>Verifikasi · Kuitansi {receipt.receipt_number}</title>
	<meta name="robots" content="noindex" />
</svelte:head>

<section class="mx-auto max-w-3xl px-4 py-10">
	<a href="/verify" class="inline-flex min-h-11 items-center text-sm font-medium text-teal-800 hover:text-teal-900">Verifikasi dokumen lain</a>

	<div class="mt-2 flex gap-3 rounded-xl border border-emerald-200 bg-emerald-50 p-5 text-emerald-900" role="status">
		<Icon name="shield-check" size={24} class="shrink-0" />
		<div>
			<h1 class="text-lg font-semibold">Kuitansi terdaftar</h1>
			<p class="mt-1 text-sm">Pembayaran ini tercatat di {receipt.issuer_name}. Cocokkan nomor dan jumlahnya dengan kuitansi yang Anda pegang.</p>
		</div>
	</div>

	{#if receipt.credited_minor}
		<p class="mt-4 flex gap-3 rounded-xl border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900">
			<Icon name="alert" size={20} class="shrink-0" />
			<span>{rupiah(receipt.credited_minor)} dari tagihan ini sudah dikembalikan setelah dibayar.</span>
		</p>
	{/if}

	<dl class="mt-6 grid gap-x-6 gap-y-4 rounded-xl border border-slate-200 bg-white p-5 text-sm sm:grid-cols-2">
		{#each rows as [label, value] (label)}
			<div>
				<dt class="text-slate-600">{label}</dt>
				<dd class="mt-0.5 font-medium text-slate-900">{value}</dd>
			</div>
		{/each}
		<div class="sm:col-span-2">
			<dt class="text-slate-600">Kode dokumen</dt>
			<dd class="mt-0.5 break-all font-mono text-xs text-slate-700">{receipt.id}</dd>
		</div>
	</dl>
	<p class="mt-4 text-sm text-slate-600">Nama pembayar disamarkan karena halaman ini bisa dibuka siapa saja.</p>
</section>
