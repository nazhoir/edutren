<script lang="ts">
// The shop for guardians: choose goods, order them, and follow the orders. Paying happens at the
// cooperative when the goods are collected.
import { ErrorState, LoadingState } from "@edutren/ui";
import { onMount } from "svelte";
import { session } from "#lib";
import { dateTimeShortId, rupiah } from "../../../shared/core/format";
import { controlClass, fieldLabelClass, fieldLabelTextClass } from "../../../shared/ui/form/control";
import { Banner, Button, confirmDialog, Dialog, EmptyState, PageHeader, StatusBadge } from "../../../shared/ui/index";
import { type Cart, cartLines, fitCart, type Product, setQty } from "./cart";

const { home }: { home: string } = $props();

interface Order {
	id: string;
	order_no: string;
	status: string;
	total_minor: number;
	recipient_name: string | null;
	created_at: string;
	items: { name: string; qty: number; price_minor: number }[];
}
const NEXT: Record<string, string> = {
	PENDING: "Sedang disiapkan koperasi.",
	READY: "Siap diambil. Bayar di koperasi saat mengambil barang.",
	DELIVERED: "Sudah diterima.",
	CANCELLED: "Dibatalkan.",
};

let products = $state.raw<Product[] | null>(null);
let orders = $state.raw<Order[]>([]);
let error = $state<string | null>(null);
let notice = $state<string | null>(null);
let problem = $state<string | null>(null);
let cart = $state.raw<Cart>({});
let checkout = $state(false);
let recipient = $state("");
let note = $state("");
let busy = $state(false);
let orderError = $state<string | null>(null);

const basket = $derived(cartLines(cart, products ?? []));

async function load() {
	error = null;
	try {
		const [goods, mine] = await Promise.all([
			session.client.api<Product[]>("/portal/parent_shop/products"),
			session.client.api<Order[]>("/portal/parent_shop/orders"),
		]);
		products = goods;
		orders = mine;
		cart = fitCart(cart, goods);
	} catch (e) {
		error = e instanceof Error ? e.message : "Toko gagal dimuat.";
	}
}

async function order(event: SubmitEvent) {
	event.preventDefault();
	if (busy || !basket.lines.length) return;
	busy = true;
	orderError = null;
	try {
		await session.client.apiWrite("/portal/parent_shop/orders", {
			method: "POST",
			body: JSON.stringify({
				recipient_name: recipient.trim() || null,
				note: note.trim() || null,
				items: basket.lines.map(({ product, qty }) => ({ product_id: product.id, qty })),
			}),
		});
		cart = {};
		note = "";
		checkout = false;
		notice = "Pesanan terkirim. Anda diberi tahu saat barangnya siap diambil.";
		await load();
	} catch (e) {
		orderError = e instanceof Error ? e.message : "Pesanan gagal dikirim.";
	} finally {
		busy = false;
	}
}

async function cancel(one: Order) {
	if (
		!(await confirmDialog({
			title: `Batalkan pesanan ${one.order_no}?`,
			message: "Barangnya kembali tersedia untuk pembeli lain.",
			confirmLabel: "Batalkan pesanan",
			cancelLabel: "Tidak jadi",
			tone: "danger",
		}))
	)
		return;
	problem = null;
	try {
		await session.client.apiWrite(`/portal/parent_shop/orders/${encodeURIComponent(one.id)}/cancel`, { method: "POST" });
		notice = `Pesanan ${one.order_no} dibatalkan.`;
	} catch (e) {
		problem = e instanceof Error ? e.message : "Pesanan gagal dibatalkan.";
	}
	await load();
}

onMount(() => void load());
</script>

<svelte:head><title>Toko · Edutren</title></svelte:head>

<div class="space-y-6 {basket.lines.length ? 'pb-24' : ''}">
	<PageHeader title="Toko" description="Pesan seragam, buku, dan perlengkapan lain untuk anak Anda." crumbs={[{ label: "Beranda", href: home }, { label: "Toko" }]} />
	{#if notice}<Banner tone="success">{notice}</Banner>{/if}
	{#if problem}<Banner tone="danger">{problem}</Banner>{/if}

	{#if error}
		<ErrorState message={error} onRetry={() => void load()} />
	{:else if !products}
		<LoadingState label="Memuat barang…" />
	{:else}
		{#if products.length === 0}
			<EmptyState icon="cart" title="Belum ada barang yang dijual" description="Barang tampil di sini setelah koperasi menambahkannya." />
		{:else}
			<ul class="grid gap-3 sm:grid-cols-2 lg:grid-cols-3" aria-label="Barang">
				{#each products as product (product.id)}
					{@const qty = cart[product.id] ?? 0}
					<li class="flex flex-col justify-between gap-3 rounded-lg border border-slate-200 bg-white p-4">
						<div>
							<p class="font-medium break-words text-slate-900">{product.name}</p>
							{#if product.description}<p class="mt-0.5 text-sm text-slate-600">{product.description}</p>{/if}
							<p class="mt-1 font-semibold text-slate-900 tabular-nums">{rupiah(product.price_minor)}</p>
							<p class="text-xs text-slate-600">{product.in_stock ? `Tersedia ${product.stock}` : "Stok habis"}</p>
						</div>
						{#if qty}
							<div class="flex items-center gap-2">
								<Button icon="minus" label="Kurangi {product.name}" onclick={() => (cart = setQty(cart, product, qty - 1))} />
								<span class="min-w-8 text-center font-semibold tabular-nums" aria-live="polite">{qty}</span>
								<Button icon="plus" label="Tambah {product.name}" disabled={qty >= product.stock} onclick={() => (cart = setQty(cart, product, qty + 1))} />
							</div>
						{:else}
							<Button full disabled={!product.in_stock} label="Tambah {product.name} ke keranjang" onclick={() => (cart = setQty(cart, product, 1))}>Tambah ke keranjang</Button>
						{/if}
					</li>
				{/each}
			</ul>
		{/if}

		{#if orders.length}
			<section aria-label="Pesanan saya" class="space-y-2">
				<h2 class="text-sm font-semibold text-slate-900">Pesanan saya</h2>
				<ul class="divide-y divide-slate-200 rounded-lg border border-slate-200 bg-white">
					{#each orders as one (one.id)}
						<li class="flex flex-wrap items-start justify-between gap-3 px-4 py-3">
							<div class="min-w-0 flex-1 basis-60 text-sm">
								<p class="flex flex-wrap items-center gap-2 font-medium text-slate-900">{one.order_no} <StatusBadge value={one.status} /></p>
								<p class="text-slate-600">{dateTimeShortId(one.created_at)}{one.recipient_name ? ` · untuk ${one.recipient_name}` : ""}</p>
								<p class="mt-1 text-slate-700">{one.items.map(({ name, qty }) => `${qty} ${name}`).join(", ")}</p>
								<p class="mt-1 text-slate-700">{NEXT[one.status] ?? ""}</p>
							</div>
							<div class="flex items-center gap-3">
								<span class="font-semibold text-slate-900 tabular-nums">{rupiah(one.total_minor)}</span>
								{#if one.status === "PENDING"}<Button label="Batalkan pesanan {one.order_no}" onclick={() => void cancel(one)}>Batalkan</Button>{/if}
							</div>
						</li>
					{/each}
				</ul>
			</section>
		{/if}
	{/if}
</div>

{#if basket.lines.length}
	<div class="sticky bottom-20 z-10 mt-4 flex flex-wrap items-center justify-between gap-3 rounded-lg border border-slate-300 bg-white px-4 py-3 shadow-lg md:bottom-4">
		<p class="text-sm text-slate-700">{basket.lines.length} barang, <span class="font-semibold text-slate-900 tabular-nums">{rupiah(basket.total)}</span></p>
		<Button variant="primary" onclick={() => { orderError = null; checkout = true; }}>Periksa pesanan</Button>
	</div>
{/if}

{#if checkout}
	<Dialog open title="Pesanan baru" onClose={() => { if (!busy) checkout = false; }}>
		<form id="shop-order" class="space-y-4" onsubmit={order}>
			{#if orderError}<Banner tone="danger">{orderError}</Banner>{/if}
			<ul class="divide-y divide-slate-100 text-sm">
				{#each basket.lines as line (line.product.id)}
					<li class="flex justify-between gap-3 py-2"><span>{line.qty} {line.product.name}</span><span class="tabular-nums">{rupiah(line.total)}</span></li>
				{/each}
				<li class="flex justify-between gap-3 py-2 font-semibold"><span>Jumlah</span><span class="tabular-nums">{rupiah(basket.total)}</span></li>
			</ul>
			<label class={fieldLabelClass}>
				<span class={fieldLabelTextClass}>Untuk siapa</span>
				<input class={controlClass} maxlength="120" bind:value={recipient} placeholder="Nama dan kelas anak" />
			</label>
			<label class={fieldLabelClass}>
				<span class={fieldLabelTextClass}>Catatan (boleh kosong)</span>
				<input class={controlClass} maxlength="300" bind:value={note} placeholder="Contoh: ukuran XL" />
			</label>
			<p class="text-sm text-slate-600">Bayar di koperasi saat mengambil barang.</p>
		</form>
		{#snippet footer()}
			<Button disabled={busy} onclick={() => (checkout = false)}>Kembali</Button>
			<Button variant="primary" loading={busy} onclick={() => (document.getElementById("shop-order") as HTMLFormElement | null)?.requestSubmit()}>Kirim pesanan</Button>
		{/snippet}
	</Dialog>
{/if}
