<script lang="ts">
// POS Cashier wired to `/api/v1/pos/products`, `/api/v1/inventory/items` (when active),
// `/api/v1/wallet` (for WALLET_CARD), and `POST /api/v1/pos`.
import { onMount } from "svelte";
import { session } from "#lib";
import { rupiah } from "../../shared/core/format";
import { Banner, Button, EmptyState, PageHeader } from "../../shared/ui/index";
import { controlClass, controlMonoClass, searchClass } from "../../shared/ui/form/control";
import { viewHref } from "../viewSlugs";

interface CatalogItem {
	id: string;
	sku: string;
	name: string;
	price_minor: number;
	stock_qty: number;
	fromInventory: boolean;
}

interface WalletLite {
	id: string;
	person_id: string;
	card_uid?: string | null;
	balance_minor: number;
	status: string;
}

interface CartLine {
	product: CatalogItem;
	qty: number;
}

const { code }: { code: string; viewKey: string } = $props();

const inventoryEnabled = $derived(session.enabledModules.includes("inventory"));
let products = $state<CatalogItem[]>([]);
let wallets = $state<WalletLite[]>([]);
let cart = $state<CartLine[]>([]);
let query = $state("");
let method = $state<"CASH" | "QRIS" | "WALLET_CARD">("CASH");
let walletId = $state("");
let cardUid = $state("");
let pin = $state("");
let loading = $state(true);
let busy = $state(false);
let notice = $state<string | null>(null);
let error = $state<string | null>(null);

const filtered = $derived.by(() => {
	const term = query.trim().toLowerCase();
	if (!term) return products;
	return products.filter((p) => `${p.name} ${p.sku}`.toLowerCase().includes(term));
});
const total = $derived(cart.reduce((sum, l) => sum + l.product.price_minor * l.qty, 0));

function makeNonce(): string {
	const c = globalThis.crypto;
	if (c && typeof c.randomUUID === "function") return c.randomUUID();
	return `pos-${Date.now()}-${Math.random().toString(16).slice(2, 10)}`;
}

function add(product: CatalogItem) {
	const existing = cart.find((l) => l.product.id === product.id);
	if (existing) existing.qty += 1;
	else cart = [...cart, { product, qty: 1 }];
}

function updateQty(id: string, delta: number) {
	cart = cart
		.map((l) => (l.product.id === id ? { ...l, qty: l.qty + delta } : l))
		.filter((l) => l.qty > 0);
}

async function load() {
	loading = true;
	error = null;
	try {
		if (inventoryEnabled) {
			const res = await session.client.apiList<{
				data?: Array<{
					id: string;
					sku?: string;
					name: string;
					unit_price_minor?: number;
					price_minor?: number;
					stock_qty?: number;
					quantity?: number;
				}>;
			}>("/inventory/items", "limit=100");
			const rows = Array.isArray(res?.data) ? res.data : [];
			products = rows.map((r) => ({
				id: r.id,
				sku: r.sku ?? r.id.slice(0, 8),
				name: r.name,
				price_minor: Number(r.unit_price_minor ?? r.price_minor ?? 0),
				stock_qty: Number(r.stock_qty ?? r.quantity ?? 0),
				fromInventory: true,
			}));
		} else {
			const res = await session.client.apiList<{
				data?: Array<{
					id: string;
					sku: string;
					name: string;
					price_minor: number;
					stock_qty: number;
				}>;
			}>("/pos/products", "limit=100");
			const rows = Array.isArray(res?.data) ? res.data : [];
			products = rows.map((r) => ({
				id: r.id,
				sku: r.sku,
				name: r.name,
				price_minor: Number(r.price_minor ?? 0),
				stock_qty: Number(r.stock_qty ?? 0),
				fromInventory: false,
			}));
		}
		if (session.enabledModules.includes("wallet")) {
			try {
				const wres = await session.client.apiList<{ data?: WalletLite[] }>("/wallet", "limit=100");
				wallets = Array.isArray(wres?.data) ? wres.data : [];
			} catch {
				wallets = [];
			}
		}
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal memuat katalog produk.";
	} finally {
		loading = false;
	}
}

function resolveWalletId(): string | undefined {
	if (walletId.trim()) return walletId.trim();
	const uid = cardUid.trim().toLowerCase();
	if (!uid) return undefined;
	return wallets.find((w) => (w.card_uid ?? "").toLowerCase() === uid)?.id;
}

async function checkout() {
	if (cart.length === 0) return;
	const resolvedWallet = method === "WALLET_CARD" ? resolveWalletId() : undefined;
	if (method === "WALLET_CARD" && !resolvedWallet) {
		error = "Pilih dompet atau masukkan UID kartu yang terdaftar sebelum memproses pembayaran.";
		return;
	}
	const selectedWallet = method === "WALLET_CARD" ? wallets.find((w) => w.id === resolvedWallet) : undefined;
	const finalCardUid = method === "WALLET_CARD" ? (cardUid.trim() || selectedWallet?.card_uid?.trim() || "") : "";
	if (method === "WALLET_CARD" && !finalCardUid) {
		error = "Dompet yang dipilih belum memiliki kartu cashless. Masukkan UID kartu terlebih dahulu.";
		return;
	}
	busy = true;
	error = null;
	notice = null;
	try {
		await session.client.apiWrite("/pos", {
			method: "POST",
			body: JSON.stringify({
				items: cart.map((l) =>
					l.product.fromInventory
						? {
								item_id: l.product.id,
								item_name: l.product.name,
								quantity: l.qty,
							}
						: {
								item_name: l.product.name,
								quantity: l.qty,
								price_minor: l.product.price_minor,
							},
				),
				payment_method: method,
				client_nonce: makeNonce(),
				wallet_id: resolvedWallet,
				card_uid: method === "WALLET_CARD" ? finalCardUid : undefined,
				pin: method === "WALLET_CARD" ? pin.trim() || undefined : undefined,
			}),
		});
		notice = `Penjualan ${rupiah(total)} (${method}) berhasil dicatat.`;
		cart = [];
		cardUid = "";
		walletId = "";
		pin = "";
		await load();
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal memproses transaksi kasir.";
	} finally {
		busy = false;
	}
}

onMount(() => void load());
</script>

<div class="space-y-4">
	<PageHeader
		title="Layar kasir (POS)"
		description={inventoryEnabled
			? "Katalog membaca master barang inventaris agar stok terpotong otomatis saat pembayaran."
			: "Pilih produk toko, atur jumlah, lalu bayar dengan tunai, QRIS, atau kartu non-tunai."}
		icon="cart"
	>
		{#snippet actions()}
			<Button size="sm" variant="secondary" href={viewHref(code, "produk")}>Kelola produk</Button>
			<Button size="sm" variant="secondary" href={viewHref(code, "penjualan")}>Riwayat penjualan</Button>
		{/snippet}
	</PageHeader>

	{#if notice}<Banner tone="success" onDismiss={() => (notice = null)}>{notice}</Banner>{/if}
	{#if error}<Banner tone="danger" onDismiss={() => (error = null)}>{error}</Banner>{/if}

	<div class="grid gap-4 lg:grid-cols-[minmax(0,1fr)_minmax(0,22rem)]">
		<section class="rounded-xl border border-slate-200 bg-white p-4">
			<input type="search" bind:value={query} placeholder="Cari nama produk atau SKU…" class={searchClass} aria-label="Cari produk" />
			{#if loading}
				<p class="py-10 text-center text-sm text-slate-500">Memuat produk…</p>
			{:else if filtered.length === 0}
				<EmptyState icon="package" title="Belum ada produk" description="Tambahkan produk atau barang inventaris sebelum berjualan." />
			{:else}
				<div class="mt-3 grid gap-2 sm:grid-cols-2 xl:grid-cols-3">
					{#each filtered as p (p.id)}
						<button
							type="button"
							onclick={() => add(p)}
							class="cursor-pointer rounded-lg border border-slate-200 p-3 text-left transition hover:border-teal-600 hover:bg-teal-50/40"
						>
							<p class="truncate text-sm font-semibold text-slate-900">{p.name}</p>
							<p class="font-mono text-[11px] text-slate-500">{p.sku} · Stok {p.stock_qty}</p>
							<p class="mt-1 text-sm font-bold text-teal-800">{rupiah(p.price_minor)}</p>
						</button>
					{/each}
				</div>
				{#if products.length === 100}
					<p class="mt-2 text-xs text-slate-500">Menampilkan 100 produk pertama. Gunakan kolom pencarian untuk produk lain.</p>
				{/if}
			{/if}
		</section>

		<section class="rounded-xl border border-slate-200 bg-white p-4">
			<h2 class="text-base font-semibold text-slate-900">Keranjang ({cart.length})</h2>
			{#if cart.length === 0}
				<p class="py-6 text-sm text-slate-500">Klik produk di kiri untuk menambahkan ke keranjang.</p>
			{:else}
				<ul class="mt-3 divide-y divide-slate-100">
					{#each cart as line (line.product.id)}
						<li class="flex items-center justify-between gap-2 py-2">
							<div class="min-w-0">
								<p class="truncate text-sm font-medium text-slate-900">{line.product.name}</p>
								<p class="text-xs text-slate-500">{rupiah(line.product.price_minor)} × {line.qty}</p>
							</div>
							<div class="flex items-center gap-1">
								<button type="button" aria-label="Kurangi jumlah {line.product.name}" class="size-8 cursor-pointer rounded border border-slate-300 text-xs hover:bg-slate-50" onclick={() => updateQty(line.product.id, -1)}>−</button>
								<button type="button" aria-label="Tambah jumlah {line.product.name}" class="size-8 cursor-pointer rounded border border-slate-300 text-xs hover:bg-slate-50" onclick={() => updateQty(line.product.id, 1)}>+</button>
							</div>
						</li>
					{/each}
				</ul>
			{/if}

			<div class="mt-4 space-y-2.5 border-t border-slate-200 pt-3">
				<div class="flex items-center justify-between text-base font-bold text-slate-900">
					<span>Total</span>
					<span>{rupiah(total)}</span>
				</div>
				<label class="block text-xs">
					<span class="mb-1 block font-medium text-slate-700">Metode pembayaran</span>
					<select class={controlClass} bind:value={method}>
						<option value="CASH">Tunai</option>
						<option value="QRIS">QRIS</option>
						<option value="WALLET_CARD">Kartu Non-Tunai / Uang Saku</option>
					</select>
				</label>
				{#if method === "WALLET_CARD"}
					{#if wallets.length > 0}
						<label class="block text-xs">
							<span class="mb-1 block font-medium text-slate-700">Akun dompet</span>
							<select
								class={controlClass}
								value={walletId}
								onchange={(e) => {
									walletId = e.currentTarget.value;
									const picked = wallets.find((w) => w.id === walletId);
									if (picked?.card_uid) cardUid = picked.card_uid;
								}}
							>
								<option value="">Pilih dompet…</option>
								{#each wallets as w (w.id)}
									<option value={w.id}>{w.card_uid || w.person_id} ({rupiah(w.balance_minor)})</option>
								{/each}
							</select>
						</label>
					{/if}
					<input class={controlMonoClass} placeholder="UID Kartu Non-Tunai" bind:value={cardUid} aria-label="UID Kartu Non-Tunai" />
					<input class={controlMonoClass} type="password" inputmode="numeric" maxlength="6" placeholder="PIN kartu (opsional)" bind:value={pin} aria-label="PIN kartu" />
				{/if}
				<Button variant="primary" full loading={busy} disabled={cart.length === 0} onclick={() => void checkout()}>
					Proses pembayaran
				</Button>
			</div>
		</section>
	</div>
</div>
