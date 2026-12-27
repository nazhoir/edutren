<script lang="ts">
// Shop home: the way to the cashier screen first, then what was sold today and what runs out.
import { ErrorState, LoadingState } from "@edutren/ui";
import { session } from "#lib";
import { buildStoreNav, menuHrefs } from "../../lib/app/shell/liveNav";
import { everyPage } from "../../lib/app/shell/pages";
import { sessionNavInput } from "../../lib/app/shell/sessionNav";
import {
	type Product,
	runningLow,
	type Sale,
	soldToday,
	startOfDay,
} from "../../lib/modules/operations/shopDay";
import { awaitingCheck, type Shift } from "../../lib/modules/operations/shopShift";
import { viewHref } from "../../lib/app/viewSlugs";
import { dayDateId, num, rupiah, timeId } from "../../lib/shared/core/format";
import { enumLabel } from "../../lib/shared/core/labels";
import { roleByCode } from "../../lib/shared/core/permissions";
import {
	Button,
	EmptyState,
	PageHeader,
	StatCard,
	StatusBadge,
} from "../../lib/shared/ui/index";

/** Enough for one day at a school shop, and for its whole shelf. */
const MAX_ROWS = 5000;

let sales = $state<Sale[]>([]);
let products = $state<Product[]>([]);
let shift = $state<Shift | null>(null);
let unchecked = $state(0);
let loading = $state(true);
let error = $state<string | null>(null);

const active = $derived(session.enabledModules.includes("pos"));
const menu = $derived(menuHrefs(buildStoreNav(sessionNavInput())));
const cashier = viewHref("pos", "kasir");
const history = viewHref("pos", "penjualan");
const stock = viewHref("pos", "stok");
const goods = viewHref("pos", "produk");
const shifts = viewHref("pos", "shift");
const manages = $derived(session.permissions.includes("STORE_MANAGE"));
const firstName = $derived(
	(session.userName ?? "Pengguna").split(/[\s,]+/)[0] ?? "Pengguna",
);
const roleLabel = $derived(
	roleByCode(session.activeContext?.role_code ?? "CASHIER").label,
);
const today = $derived(soldToday(sales, new Date()));
const low = $derived(runningLow(products));

type Listing<T> = { data?: T[]; meta?: { next_cursor?: string | null } };

function reader<T>(path: string, enough: (rows: T[]) => boolean) {
	return async (cursor?: string) => {
		const body = await session.client.apiList<Listing<T>>(
			path,
			cursor ? `limit=100&cursor=${cursor}` : "limit=100",
		);
		const items = body.data ?? [];
		return { items, next: enough(items) ? null : body.meta?.next_cursor };
	};
}

async function load() {
	loading = true;
	error = null;
	const midnight = startOfDay(new Date()).getTime();
	try {
		const [sold, shelf, own, recent] = await Promise.all([
			// Newest first: stop at the first page that reaches yesterday.
			everyPage(
				reader<Sale>("/pos", (rows) =>
					rows.some((row) => new Date(row.created_at).getTime() < midnight),
				),
				MAX_ROWS,
			),
			everyPage(
				reader<Product>("/pos/products", () => false),
				MAX_ROWS,
			),
			session.client.apiList<{ data: Shift | null }>("/pos/shifts/current"),
			manages
				? session.client.apiList<Listing<Shift>>("/pos/shifts", "limit=100")
				: null,
		]);
		shift = own.data;
		unchecked = awaitingCheck(recent?.data ?? []);
		sales = sold.items;
		products = shelf.items;
	} catch (e) {
		error = e instanceof Error ? e.message : "Data toko gagal dimuat.";
	} finally {
		loading = false;
	}
}

// Wait for the session: the active modules decide whether there is a shop to read.
let asked = false;
$effect(() => {
	if (!session.hydrated || asked) return;
	asked = true;
	if (active) void load();
	else loading = false;
});
</script>

<svelte:head>
	<title>Beranda toko · Edutren</title>
</svelte:head>

<PageHeader
	title="Assalamu'alaikum, {firstName}"
	description="{dayDateId(new Date())} · {roleLabel} · {session.activeContext?.workspace_name ?? ''}"
	icon="store"
>
	{#snippet actions()}
		{#if menu.has(cashier)}
			<Button variant="primary" icon="cart" href={cashier}>Buka layar kasir</Button>
		{/if}
	{/snippet}
</PageHeader>

{#if loading}
	<LoadingState label="Memuat data toko…" />
{:else if !active}
	<EmptyState
		icon="store"
		title="Toko belum dibuka di lembaga ini"
		description="Minta admin lembaga mengaktifkan modul Kasir & Kantin. Layanan kepegawaian Anda tetap dapat dibuka dari menu."
	/>
{:else if error}
	<ErrorState title="Data toko gagal dimuat" message={error} onRetry={() => void load()} />
{:else}
	<div class="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
		<StatCard
			label="Penjualan hari ini"
			value={rupiah(today.total)}
			icon="receipt"
			tone="accent"
			href={history}
			hint={today.count ? `${num(today.count)} transaksi` : "Belum ada transaksi"}
		/>
		<StatCard
			label="Barang perlu diisi ulang"
			value={num(low.length)}
			icon="box"
			tone={low.length ? "warning" : "success"}
			href={stock}
			hint={low.length ? "Stok sudah di batas minimum" : "Semua stok di atas batas minimum"}
		/>
		{#if manages}
			<StatCard
				label="Shift perlu diperiksa"
				value={num(unchecked)}
				icon="clock"
				tone={unchecked ? "warning" : "success"}
				href={shifts}
				hint={unchecked ? "Cocokkan uangnya, lalu verifikasi" : "Semua shift sudah diverifikasi"}
			/>
		{:else}
			<StatCard
				label="Shift Anda"
				value={shift ? "Terbuka" : "Belum dibuka"}
				icon="clock"
				tone={shift ? "success" : "warning"}
				href={cashier}
				hint={shift ? `Sejak pukul ${timeId(shift.opened_at)}, tutup setelah selesai` : "Buka shift di layar kasir"}
			/>
		{/if}
	</div>

	<div class="mt-4 grid items-start gap-4 lg:grid-cols-2">
		<section class="rounded-lg border border-slate-200 bg-white p-4">
			<div class="flex items-center justify-between gap-2">
				<h2 class="text-sm font-semibold text-slate-900">Penjualan terakhir</h2>
				{#if sales.length > 0}
					<a href={history} class="-my-3 inline-flex min-h-11 items-center text-sm font-medium text-teal-800 hover:underline">Semua penjualan</a>
				{/if}
			</div>
			{#if sales.length > 0}
				<ul class="mt-2 -mb-2 divide-y divide-slate-100 text-sm">
					{#each sales.slice(0, 5) as sale (sale.id)}
						<li class="flex items-center justify-between gap-3 py-2.5">
							<span class="min-w-0">
								<span class="block truncate font-medium text-slate-900">{sale.buyer_name || sale.sale_number}</span>
								<span class="block text-xs text-slate-600">{timeId(sale.created_at)} · {enumLabel(sale.payment_method)}</span>
							</span>
							<span class="flex shrink-0 items-center gap-2">
								{#if sale.status === "VOIDED"}<StatusBadge value={sale.status} />{/if}
								<span class="font-semibold text-slate-900 tabular-nums">{rupiah(sale.total_minor)}</span>
							</span>
						</li>
					{/each}
				</ul>
			{:else}
				<p class="mt-2 text-sm text-slate-600">Belum ada penjualan. Transaksi dari layar kasir tampil di sini.</p>
			{/if}
		</section>

		<section class="rounded-lg border border-slate-200 bg-white p-4">
			<div class="flex items-center justify-between gap-2">
				<h2 class="text-sm font-semibold text-slate-900">Perlu diisi ulang</h2>
				{#if low.length > 0}
					<a href={stock} class="-my-3 inline-flex min-h-11 items-center text-sm font-medium text-teal-800 hover:underline">Semua stok</a>
				{/if}
			</div>
			{#if low.length > 0}
				<ul class="mt-2 -mb-2 divide-y divide-slate-100 text-sm">
					{#each low.slice(0, 5) as product (product.id)}
						<li class="flex items-center justify-between gap-3 py-2.5">
							<span class="min-w-0 truncate font-medium text-slate-900">{product.name}</span>
							<span class="shrink-0 text-xs text-slate-600">
								sisa <span class="text-sm font-semibold text-slate-900 tabular-nums">{num(product.stock_qty)}</span>
								dari minimum {num(product.min_stock)}
							</span>
						</li>
					{/each}
				</ul>
			{:else if products.length === 0}
				<p class="mt-2 text-sm text-slate-600">
					{manages
						? "Belum ada produk toko. Tambahkan barang dan harganya agar bisa dijual kasir."
						: "Belum ada produk toko. Pengelola toko yang menambahkan barang dan harganya."}
				</p>
				{#if manages}
					<div class="mt-3"><Button icon="plus" href={goods}>Tambah produk</Button></div>
				{/if}
			{:else}
				<p class="mt-2 text-sm text-slate-600">Tidak ada barang yang menipis.</p>
			{/if}
		</section>
	</div>
{/if}
