<script lang="ts">
// Cashier: sells the shop's own products (`/api/v1/pos/products`). A shop that has none yet and
// uses Inventaris keeps selling the goods listed there.
import { onMount } from "svelte";
import { EdutrenApiError } from "@edutren/api-client";
import { session } from "#lib";
import { num, rupiah, timeId } from "../../../shared/core/format";
import { Banner, Button, EmptyState, PageHeader } from "../../../shared/ui/index";
import { controlClass, controlMonoClass } from "../../../shared/ui/form/control";
import MoneyInput from "../../../shared/ui/form/MoneyInput.svelte";
import EntityPicker from "../../../app/data/EntityPicker.svelte";
import { everyPage } from "../../../app/shell/pages";
import { areaFor } from "../../../app/shell/routes";
import { drawer, type Shift } from "../shopShift";
import { viewHref } from "../../../app/viewSlugs";
import { holds } from "../../../app/data/writeAccess";
import { changeFor, likelyCash } from "../cash";
import CloseShift from "./shop/CloseShift.svelte";
import OpenShift from "./shop/OpenShift.svelte";
import Receipt from "./shop/Receipt.svelte";

interface CatalogItem {
	id: string;
	sku: string;
	name: string;
	price_minor: number;
	stock_qty: number;
	/** The server refuses to sell more than the stock. */
	counted: boolean;
	fromInventory: boolean;
	outlet_id?: string;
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

/** Who may change the catalogue; a cashier only sells from it. */
const manages = $derived(
	holds(
		{
			isSuperadmin: session.isSuperadmin,
			permissions: session.permissions,
			enabledModules: session.enabledModules,
		},
		"STORE_MANAGE",
	),
);
/** Inventaris is outside the shop's own menu. */
const opensInventory = $derived(areaFor(session.workContext) !== "store");
const inventoryEnabled = $derived(session.enabledModules.includes("inventory"));
let products = $state<CatalogItem[]>([]);
let outlets = $state<{ id: string; name: string; status: string }[]>([]);
/** The cashier's own open shift; goods of the shop are only sold inside one. */
let shift = $state<Shift | null>(null);
let closing = $state(false);
/** No product of the shop itself is on sale, so the goods come from Inventaris. */
let fromInventory = $state(false);
let wallet = $state<WalletLite | null>(null);
let cart = $state<CartLine[]>([]);
let query = $state("");
let method = $state<"CASH" | "QRIS" | "WALLET_CARD">("CASH");
let cardUid = $state("");
/** Cash the buyer hands over; empty when it is the exact amount. */
let received = $state<number | null>(null);
let pin = $state("");
let loading = $state(true);
let busy = $state(false);
/** Names this cart to the server, which records it once however often it is sent. */
let nonce = "";
let notice = $state<string | null>(null);
/** The sale that was just paid, for its receipt. */
let sold = $state<{ id: string } | null>(null);
let printing = $state(false);
/** What the buyer of the last sale gets back. */
let giveBack = $state(0);
let error = $state<string | null>(null);

const filtered = $derived.by(() => {
	const term = query.trim().toLowerCase();
	return products.filter(
		(p) =>
			(!shift || !p.outlet_id || p.outlet_id === shift.outlet_id) &&
			(!term || `${p.name} ${p.sku}`.toLowerCase().includes(term)),
	);
});
const total = $derived(cart.reduce((sum, l) => sum + l.product.price_minor * l.qty, 0));

const change = $derived(method === "CASH" ? changeFor(total, received) : null);
const cashShort = $derived(cart.length > 0 && change !== null && change < 0);

/** What the picked wallet still needs for this cart. */
const walletShort = $derived(
	method === "WALLET_CARD" && wallet ? Math.max(0, total - wallet.balance_minor) : 0,
);
const blocked = $derived(
	cashShort
		? "Uang yang diterima masih kurang"
		: method === "WALLET_CARD" && wallet && wallet.status !== "ACTIVE"
			? "Dompet ini sedang dibekukan"
			: walletShort > 0
				? "Saldo dompet kurang"
				: null,
);

const outletName = $derived(
	outlets.find((outlet) => outlet.id === shift?.outlet_id)?.name ?? "outlet",
);
const openOutlets = $derived(outlets.filter((outlet) => outlet.status === "OPEN"));
/** Shop goods wait for a shift; goods from Inventaris belong to no outlet. */
const needsShift = $derived(!shift && !fromInventory && products.length > 0);

const PAID_WITH = {
	CASH: "tunai",
	QRIS: "lewat QRIS",
	WALLET_CARD: "dengan kartu nontunai",
};

function makeNonce(): string {
	const c = globalThis.crypto;
	if (c && typeof c.randomUUID === "function") return c.randomUUID();
	return `pos-${Date.now()}-${Math.random().toString(16).slice(2, 10)}`;
}

const atLimit = (product: CatalogItem, qty: number) =>
	product.counted && qty >= product.stock_qty;

/** Why this product cannot be sold yet. */
function unsellable(product: CatalogItem): string | null {
	if (product.price_minor <= 0) return "Belum ada harga";
	return atLimit(product, 0) ? "Stok habis" : null;
}

function add(product: CatalogItem) {
	if (cart.length === 0) nonce = makeNonce();
	const existing = cart.find((l) => l.product.id === product.id);
	if (existing) {
		if (!atLimit(product, existing.qty)) existing.qty += 1;
	}
	else cart = [...cart, { product, qty: 1 }];
}

function updateQty(id: string, delta: number) {
	cart = cart
		.map((l) => (l.product.id === id ? { ...l, qty: l.qty + delta } : l))
		.filter((l) => l.qty > 0);
}

/** Products the cashier can search; a page of the server holds only 100. */
const MAX_PRODUCTS = 5000;

async function readAll<T>(path: string): Promise<T[]> {
	const { items } = await everyPage<T>(async (cursor) => {
		const body = await session.client.apiList<{
			data?: T[];
			meta?: { next_cursor?: string | null };
		}>(path, cursor ? `limit=100&cursor=${cursor}` : "limit=100");
		return { items: body.data ?? [], next: body.meta?.next_cursor };
	}, MAX_PRODUCTS);
	return items;
}

async function load() {
	loading = true;
	try {
		const [own, places, current] = await Promise.all([
			readAll<{
				id: string;
				sku: string;
				name: string;
				outlet_id: string;
				price_minor: number;
				stock_qty: number;
				track_stock: boolean;
				status: string;
			}>("/pos/products"),
			readAll<{ id: string; name: string; status: string }>("/pos/outlets"),
			session.client.apiList<{ data: Shift | null }>("/pos/shifts/current"),
		]);
		outlets = places;
		shift = current.data;
		fromInventory = inventoryEnabled && own.length === 0;
		if (fromInventory) {
			const rows = await readAll<{
				id: string;
				sku?: string;
				name: string;
				unit_price_minor?: number;
				quantity?: number;
			}>("/inventory/items");
			products = rows.map((r) => ({
				id: r.id,
				sku: r.sku ?? "",
				name: r.name,
				price_minor: Number(r.unit_price_minor ?? 0),
				stock_qty: Number(r.quantity ?? 0),
				counted: true,
				fromInventory: true,
			}));
		} else {
			products = own
				.filter((r) => r.status === "ACTIVE")
				.map((r) => ({
					id: r.id,
					sku: r.sku,
					name: r.name,
					outlet_id: r.outlet_id,
					price_minor: Number(r.price_minor ?? 0),
					stock_qty: Number(r.stock_qty ?? 0),
					counted: r.track_stock,
					fromInventory: false,
				}));
		}
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal memuat katalog produk.";
	} finally {
		loading = false;
	}
}

/** The picked wallet, or the one the scanned card belongs to. */
async function findWallet(): Promise<WalletLite | null> {
	const uid = cardUid.trim();
	if (wallet || !uid) return wallet;
	const body = await session.client.apiList<{ data?: WalletLite[] }>(
		"/wallet",
		new URLSearchParams({ q: uid, limit: "100" }).toString(),
	);
	return (
		body.data?.find(
			(row) => (row.card_uid ?? "").toLowerCase() === uid.toLowerCase(),
		) ?? null
	);
}

async function checkout() {
	if (cart.length === 0 || cashShort) return;
	let paying: WalletLite | null = null;
	if (method === "WALLET_CARD") {
		try {
			paying = await findWallet();
		} catch (e) {
			error = e instanceof Error ? e.message : "Gagal mencari dompet.";
			return;
		}
		// Shows the balance of a card that was only scanned.
		wallet = paying;
		if (!paying) {
			error = "Pilih dompet atau tempelkan kartu yang terdaftar sebelum memproses pembayaran.";
			return;
		}
	}
	const finalCardUid = paying ? cardUid.trim() || paying.card_uid?.trim() || "" : "";
	if (paying && !finalCardUid) {
		error = "Dompet yang dipilih belum memiliki kartu non-tunai. Isi nomor kartunya dulu.";
		return;
	}
	if (blocked) {
		error = `${blocked}.`;
		return;
	}
	busy = true;
	error = null;
	notice = null;
	sold = null;
	try {
		const reply = await session.client.apiWrite<{ id: string }>("/pos", {
			method: "POST",
			body: JSON.stringify({
				items: cart.map((l) =>
					l.product.fromInventory
						? {
								item_id: l.product.id,
								item_name: l.product.name,
								quantity: l.qty,
							}
						: { product_id: l.product.id, quantity: l.qty },
				),
				payment_method: method,
				client_nonce: nonce,
				wallet_id: paying?.id,
				card_uid: paying ? finalCardUid : undefined,
				pin: paying ? pin.trim() || undefined : undefined,
				cash_received_minor:
					method === "CASH" ? (received ?? undefined) : undefined,
			}),
		});
		notice = `Penjualan ${rupiah(total)} ${PAID_WITH[method]} berhasil dicatat.`;
		giveBack = change ?? 0;
		sold = reply.data;
		cart = [];
		received = null;
		cardUid = "";
		wallet = null;
		pin = "";
		await load();
	} catch (e) {
		if (e instanceof EdutrenApiError && e.body.code === "DUPLICATE_SALE")
			error =
				"Penjualan ini sudah tercatat pada percobaan sebelumnya. Periksa di Riwayat penjualan, lalu kosongkan keranjang.";
		else
			error =
				e instanceof Error ? e.message : "Gagal memproses transaksi kasir.";
		// Another register may have sold the last goods or changed a price.
		await load();
		cart = cart.flatMap((line) => {
			const product = products.find((p) => p.id === line.product.id);
			return product ? [{ product, qty: line.qty }] : [];
		});
	} finally {
		busy = false;
	}
}

onMount(() => void load());
</script>

<div class="space-y-4">
	<PageHeader
		title="Layar kasir (POS)"
		description="Pilih produk, atur jumlah, lalu bayar dengan tunai, QRIS, atau kartu non-tunai."
		icon="cart"
	>
		{#snippet actions()}
			{#if fromInventory && opensInventory}
				<Button size="sm" variant="secondary" href={viewHref("inventory", "barang")}>Kelola barang inventaris</Button>
			{/if}
			{#if manages}
				<Button size="sm" variant="secondary" href={viewHref(code, "produk")}>Kelola produk</Button>
			{/if}
			<Button size="sm" variant="secondary" href={viewHref(code, "penjualan")}>Riwayat penjualan</Button>
		{/snippet}
	</PageHeader>

	{#if notice}
		<Banner tone="success" onDismiss={() => (notice = null)}>
			{notice}
			{#if sold && giveBack > 0}<strong class="mt-1 block text-lg tabular-nums">Kembalian {rupiah(giveBack)}</strong>{/if}
			{#snippet actions()}
				{#if sold}<Button icon="printer" onclick={() => (printing = true)}>Cetak struk</Button>{/if}
			{/snippet}
		</Banner>
	{/if}
	{#if error}<Banner tone="danger" onDismiss={() => (error = null)}>{error}</Banner>{/if}

	{#if fromInventory && products.length > 0}
		<Banner tone="info">Toko belum punya produk sendiri, jadi kasir menjual barang dari Inventaris. Setelah ada produk di menu Produk &amp; harga, kasir hanya menjual produk toko.</Banner>
	{/if}

	{#if shift}
		<div class="flex flex-wrap items-center justify-between gap-x-4 gap-y-2 rounded-xl border border-slate-200 bg-white px-4 py-2.5">
			<p class="text-sm text-slate-700">
				Shift Anda di <strong class="text-slate-900">{outletName}</strong>, dibuka pukul {timeId(shift.opened_at)}. Tunai di laci seharusnya <strong class="whitespace-nowrap text-slate-900 tabular-nums">{rupiah(drawer(shift).expected)}</strong>.
			</p>
			<Button onclick={() => (closing = true)} reason={cart.length > 0 ? "Selesaikan atau kosongkan keranjang dulu" : null}>Tutup shift</Button>
		</div>
	{/if}

	{#if loading && products.length === 0}
		<p class="py-10 text-center text-sm text-slate-600">Memuat produk…</p>
	{:else if needsShift && openOutlets.length > 0}
		<OpenShift
			outlets={openOutlets}
			onOpened={() => {
				notice = null;
				sold = null;
				void load();
			}}
		/>
	{:else if needsShift}
		<EmptyState icon="store" title="Tidak ada outlet yang dibuka" description={manages ? "Ubah status outlet menjadi Dibuka agar kasir dapat membuka shift." : "Minta pengelola toko membuka outletnya, lalu muat ulang halaman ini."}>
			{#if manages}<Button variant="primary" href={viewHref(code, "outlet")}>Atur outlet</Button>{/if}
		</EmptyState>
	{:else}
	<div class="grid gap-4 lg:grid-cols-[minmax(0,1fr)_minmax(0,22rem)]">
		<section class="rounded-xl border border-slate-200 bg-white p-4">
			<input type="search" bind:value={query} placeholder="Cari nama produk atau SKU…" class={controlClass} aria-label="Cari produk" />
			{#if loading}
				<p class="py-10 text-center text-sm text-slate-500">Memuat produk…</p>
			{:else if filtered.length === 0}
				<EmptyState icon="package" title={products.length ? "Produk tidak ditemukan" : "Belum ada produk"} description={products.length ? `Tidak ada produk yang memuat "${query.trim()}".` : manages ? "Tambahkan produk di menu Produk & harga sebelum berjualan." : "Minta pengelola toko menambahkan produk di menu Produk & harga."} />
			{:else}
				<div class="mt-3 grid gap-2 sm:grid-cols-2 xl:grid-cols-3">
					{#each filtered as p (p.id)}
						<button
							type="button"
							onclick={() => add(p)}
							disabled={Boolean(unsellable(p))}
							class="cursor-pointer rounded-lg border border-slate-200 p-3 text-left transition enabled:hover:border-teal-600 enabled:hover:bg-teal-50/40 disabled:cursor-not-allowed disabled:bg-slate-50"
						>
							<p class="truncate text-sm font-semibold text-slate-900">{p.name}</p>
							<p class="font-mono text-xs text-slate-600">{p.sku}{p.counted ? ` · Stok ${p.stock_qty}` : " · Stok tidak dihitung"}</p>
							{#if unsellable(p)}
								<p class="mt-1 text-sm font-medium text-slate-600">{unsellable(p)}</p>
							{:else}
								<p class="mt-1 text-sm font-bold text-teal-800">{rupiah(p.price_minor)}</p>
							{/if}
						</button>
					{/each}
				</div>
			{/if}
		</section>

		<section class="rounded-xl border border-slate-200 bg-white p-4">
			<div class="flex min-h-11 items-center justify-between gap-2">
				<h2 class="text-base font-semibold text-slate-900">Keranjang ({cart.length})</h2>
				{#if cart.length > 0}<Button size="sm" onclick={() => { cart = []; received = null; }}>Kosongkan</Button>{/if}
			</div>
			{#if cart.length === 0}
				<p class="py-6 text-sm text-slate-500">Pilih produk untuk memasukkannya ke keranjang.</p>
			{:else}
				<ul class="mt-3 divide-y divide-slate-100">
					{#each cart as line (line.product.id)}
						<li class="flex items-center justify-between gap-2 py-2">
							<div class="min-w-0">
								<p class="truncate text-sm font-medium text-slate-900">{line.product.name}</p>
								<p class="text-xs text-slate-500">{rupiah(line.product.price_minor)} × {line.qty}</p>
							</div>
							<div class="flex items-center gap-1">
								<button type="button" aria-label="Kurangi jumlah {line.product.name}" class="size-11 cursor-pointer rounded border border-slate-300 text-base hover:bg-slate-50" onclick={() => updateQty(line.product.id, -1)}>−</button>
								<button type="button" aria-label="Tambah jumlah {line.product.name}" disabled={atLimit(line.product, line.qty)} class="size-11 cursor-pointer rounded border border-slate-300 text-base enabled:hover:bg-slate-50 disabled:cursor-not-allowed disabled:text-slate-400" onclick={() => updateQty(line.product.id, 1)}>+</button>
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
				{#if method === "CASH" && cart.length > 0}
					<div>
						<label class="mb-1 block text-xs font-medium text-slate-700" for="pos-received">Uang diterima</label>
						<MoneyInput id="pos-received" value={received} onChange={(minor) => (received = minor)} invalid={cashShort} describedBy="pos-change" />
						<div class="mt-2 grid grid-cols-3 gap-2">
							{#each likelyCash(total) as amount (amount)}
								<Button full label="Uang diterima {rupiah(amount)}" onclick={() => (received = amount)}>{num(amount / 100)}</Button>
							{/each}
						</div>
						<p id="pos-change" class="mt-2 text-sm {cashShort ? 'font-medium text-rose-700' : 'text-slate-700'}" aria-live="polite">
							{#if change === null}
								Kosongkan bila uangnya pas.
							{:else if change < 0}
								Uangnya kurang {rupiah(-change)}.
							{:else}
								<span class="flex items-baseline justify-between gap-2">Kembalian <strong class="text-lg text-slate-900 tabular-nums">{rupiah(change)}</strong></span>
							{/if}
						</p>
					</div>
				{/if}
				{#if method === "WALLET_CARD"}
					<div class="text-xs">
						<label class="mb-1 block font-medium text-slate-700" for="pos-wallet">Pemilik dompet</label>
						<EntityPicker
							id="pos-wallet"
							table="mod_wallets"
							value={wallet?.id ?? null}
							placeholder="Cari nama atau nomor kartu…"
							onChange={() => {}}
							onPick={(row) => {
								wallet = row as WalletLite | null;
								cardUid = wallet?.card_uid ?? "";
							}}
						/>
						{#if wallet}
							<p class="mt-2 flex items-baseline justify-between gap-2 text-sm {walletShort > 0 ? 'font-medium text-rose-700' : 'text-slate-700'}" aria-live="polite">
								<span>Saldo dompet{#if walletShort > 0}, kurang {rupiah(walletShort)}{/if}</span>
								<strong class="tabular-nums">{rupiah(wallet.balance_minor)}</strong>
							</p>
						{/if}
					</div>
					<label class="block text-xs">
						<span class="mb-1 block font-medium text-slate-700">Nomor kartu</span>
						<input
							class={controlMonoClass}
							placeholder="Tempelkan kartu pada pembaca"
							bind:value={cardUid}
							oninput={() => {
								// Another card belongs to another wallet.
								if (cardUid.trim() !== (wallet?.card_uid ?? "")) wallet = null;
							}}
							onchange={() =>
								void findWallet()
									.then((found) => (wallet = found))
									.catch(() => {})}
						/>
					</label>
					<label class="block text-xs">
						<span class="mb-1 block font-medium text-slate-700">PIN kartu</span>
						<input class={controlMonoClass} type="password" inputmode="numeric" autocomplete="off" maxlength="6" placeholder="Isi bila kartu memakai PIN" bind:value={pin} />
					</label>
				{/if}
				<Button variant="primary" full loading={busy} reason={cart.length === 0 ? "Pilih barangnya dulu" : blocked} onclick={() => void checkout()}>
					Proses pembayaran
				</Button>
			</div>
		</section>
	</div>
	{/if}
</div>

{#if printing && sold}
	<Receipt row={{ ...sold }} onClose={() => (printing = false)} onDone={() => (printing = false)} />
{/if}

{#if closing && shift}
	<CloseShift
		row={{ ...shift }}
		onClose={() => (closing = false)}
		onDone={(message) => {
			closing = false;
			shift = null;
			sold = null;
			notice = message;
			void load();
		}}
	/>
{/if}
