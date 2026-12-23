<script lang="ts">
// What the shop owes for sold goods on consignment, per owner, and the button that settles it.
import { onMount } from "svelte";
import { session } from "#lib";
import { num, rupiah } from "../../../shared/core/format";
import {
	Banner,
	Button,
	EmptyState,
	PageHeader,
} from "../../../shared/ui/index";
import { type ConsignorDue, type SoldGoods, sortDues } from "../../consignment";
import { viewHref } from "../../viewSlugs";
import { holds } from "../../writeAccess";
import PayConsignor from "./PayConsignor.svelte";
import SetConsignor from "./SetConsignor.svelte";

const { code }: { code: string; viewKey: string } = $props();

const manages = $derived(
	holds(session, "STORE_MANAGE") && !session.viewOnly(code),
);
let rows = $state<ConsignorDue[]>([]);
let loading = $state(true);
let error = $state<string | null>(null);
let notice = $state<string | null>(null);
let naming = $state<SoldGoods | null>(null);
let paying = $state<(ConsignorDue & { supplier_id: string }) | null>(null);

const dues = $derived(sortDues(rows));

async function load() {
	loading = true;
	error = null;
	try {
		const body = await session.client.apiList<{ data?: ConsignorDue[] }>(
			"/pos/consignment",
		);
		rows = body.data ?? [];
	} catch (e) {
		error = e instanceof Error ? e.message : "Utang titipan gagal dimuat.";
	} finally {
		loading = false;
	}
}

onMount(() => void load());
</script>

{#snippet goods(items: SoldGoods[], unowned: boolean)}
	<ul class="divide-y divide-slate-100 text-sm">
		{#each items as item (item.product_id)}
			<li class="flex items-center justify-between gap-3 px-4 py-2.5">
				<span class="min-w-0">
					<span class="font-medium text-slate-900">{item.product_name}</span>
					<span class="block text-slate-600">{item.quantity < 0 ? `${num(-item.quantity)} batal terjual` : `${num(item.quantity)} terjual`}</span>
				</span>
				<span class="flex shrink-0 flex-col items-end gap-2 text-slate-900 tabular-nums sm:flex-row sm:items-center sm:gap-4">
					{rupiah(item.amount_minor)}
					{#if unowned && manages}
						<Button label="Isi penitip {item.product_name}" onclick={() => (naming = item)}>Isi penitip</Button>
					{/if}
				</span>
			</li>
		{/each}
	</ul>
{/snippet}

<div class="space-y-4">
	<PageHeader
		title="Utang titipan"
		description="Barang titipan yang sudah terjual dan belum dibayar ke pemiliknya. Nilainya memakai harga pokok saat barang terjual."
		icon="notebook"
	>
		{#snippet actions()}
			<Button href={viewHref(code, "pembayaran-titipan")}>Riwayat pembayaran</Button>
		{/snippet}
	</PageHeader>

	{#if notice}<Banner tone="success" onDismiss={() => (notice = null)}>{notice}</Banner>{/if}

	{#if loading && rows.length === 0}
		<p class="py-10 text-center text-sm text-slate-600" role="status">Memuat utang titipan…</p>
	{:else if error}
		<Banner tone="danger" title="Utang titipan gagal dimuat">
			{error}
			{#snippet actions()}<Button onclick={() => void load()}>Coba lagi</Button>{/snippet}
		</Banner>
	{:else if rows.length === 0}
		<EmptyState
			icon="check-circle"
			title="Tidak ada utang titipan"
			description="Saat kasir menjual barang bertanda Barang titipan, nilainya tampil di sini sampai Anda membayar pemiliknya."
		>
			{#if manages}<Button href={viewHref(code, "produk")}>Buka produk toko</Button>{/if}
		</EmptyState>
	{:else}
		{#if dues.unowned.length > 0}
			<section class="overflow-hidden rounded-lg border border-amber-300 bg-white" aria-labelledby="unowned-title">
				<div class="border-b border-amber-200 bg-amber-50 px-4 py-3">
					<h2 id="unowned-title" class="font-semibold text-amber-950">Penitipnya belum diisi</h2>
					<p class="text-sm text-amber-900">{manages ? "Isi pemilik barangnya, lalu utangnya bisa dibayar." : "Pengelola toko perlu mengisi penitip di data barang sebelum utangnya bisa dibayar."}</p>
				</div>
				{@render goods(dues.unowned, true)}
			</section>
		{/if}

		{#if dues.payable.length > 1}
			<p class="text-sm text-slate-700">Total ke {num(dues.payable.length)} penitip: <strong class="text-slate-900 tabular-nums">{rupiah(dues.total)}</strong></p>
		{/if}
		{#each dues.payable as due (due.supplier_id)}
			<section class="overflow-hidden rounded-lg border border-slate-200 bg-white" aria-labelledby="due-{due.supplier_id}">
				<div class="flex flex-wrap items-center justify-between gap-x-4 gap-y-3 border-b border-slate-200 px-4 py-3">
					<div class="min-w-0">
						<h2 id="due-{due.supplier_id}" class="truncate text-base font-semibold text-slate-900">{due.supplier_name}</h2>
						<p class="text-sm text-slate-600">{num(due.items.length)} jenis barang</p>
					</div>
					{#if manages}
						<Button variant="primary" onclick={() => (paying = due)}>Bayar {rupiah(due.total_minor)}</Button>
					{:else}
						<strong class="text-base text-slate-900 tabular-nums">{rupiah(due.total_minor)}</strong>
					{/if}
				</div>
				{@render goods(due.items, false)}
			</section>
		{/each}

		{#each dues.ahead as due (due.supplier_id)}
			<section class="overflow-hidden rounded-lg border border-slate-200 bg-white" aria-labelledby="ahead-{due.supplier_id}">
				<div class="border-b border-slate-200 px-4 py-3">
					<h2 id="ahead-{due.supplier_id}" class="text-base font-semibold text-slate-900">{due.supplier_name}</h2>
					<p class="text-sm text-slate-700">Sudah dibayar lebih {rupiah(-due.total_minor)} karena ada penjualan yang dibatalkan. Kelebihannya dipotong dari pembayaran berikutnya.</p>
				</div>
				{@render goods(due.items, false)}
			</section>
		{/each}
	{/if}
</div>

{#if paying}
	<PayConsignor
		due={paying}
		onClose={() => (paying = null)}
		onChanged={() => {
			paying = null;
			notice = null;
			void load();
		}}
		onPaid={(message) => {
			paying = null;
			notice = message;
			void load();
		}}
	/>
{/if}

{#if naming}
	<SetConsignor
		item={naming}
		onClose={() => (naming = null)}
		onSaved={(message) => {
			naming = null;
			notice = message;
			void load();
		}}
	/>
{/if}
