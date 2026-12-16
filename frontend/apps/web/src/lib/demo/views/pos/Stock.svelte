<script lang="ts">
	// Stok & opname toko: stok per produk, status habis/menipis, nilai persediaan (HPP), koreksi hasil
	// hitung fisik, dan pesanan restok otomatis untuk produk di bawah stok minimum.
	import { rupiah } from "../../core/format";
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { scoped } from "../../data/scope";
	import { actionsFor, type RowAction } from "../../data/workflows";
	import { demo } from "../../state/demo.svelte";
	import { ApiError, createQuery, perform } from "../../state/query.svelte";
	import ActionDialog from "../../ui/ActionDialog.svelte";
	import Button from "../../ui/Button.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatCard from "../../ui/StatCard.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";
	import Tabs from "../../ui/Tabs.svelte";
	import type { CustomViewProps } from "../index";

	const { module, view }: CustomViewProps = $props();
	let filter = $state("");
	let outletId = $state("");
	let target = $state<Row[]>([]);
	let action = $state<RowAction | null>(null);
	const adjust = actionsFor("pos_products").find((a) => a.key === "adjust") ?? null;
	const outlets = $derived(scoped("pos_outlets"));

	const level = (p: Row) => (Number(p.stock_qty) <= 0 ? "Habis" : Number(p.stock_qty) < Number(p.min_stock) ? "Menipis" : "Aman");
	const query = createQuery(() => {
		if (!demo.can(["STORE_SELL", "STORE_MANAGE"])) throw new ApiError(403, "PERMISSION_DENIED", "Memerlukan izin toko.");
		return scoped("pos_products", (p) => p.status === "ACTIVE" && (!outletId || p.outlet_id === outletId)).sort((a, b) => Number(a.stock_qty) - Number(b.stock_qty));
	});

	async function restock(products: Row[]) {
		const low = products.filter((p) => Number(p.stock_qty) < Number(p.min_stock));
		const byOutlet = new Map<string, Row[]>();
		for (const p of low) byOutlet.set(String(p.outlet_id), [...(byOutlet.get(String(p.outlet_id)) ?? []), p]);
		const supplier = db.first("pos_suppliers", (s) => s.status === "ACTIVE");
		await perform(() => {
			for (const [outlet, list] of byOutlet) {
				const o = db.get("pos_outlets", outlet);
				const po = db.insert("pos_purchases", { scope_type: "INSTITUTION", scope_id: o?.scope_id, purchase_number: `PO/2026/${String(db.count("pos_purchases") + 1).padStart(4, "0")}`, outlet_id: outlet, supplier_id: supplier?.id ?? null, ordered_on: new Date().toISOString().slice(0, 10), received_on: null, total_minor: list.reduce((n, p) => n + (Number(p.min_stock) * 3 - Number(p.stock_qty)) * Number(p.cost_minor), 0), payment_status: "UNPAID", status: "DRAFT", note: "Restok otomatis dari stok menipis" });
				for (const p of list) db.insert("pos_purchase_items", { purchase_id: po.id, product_id: p.id, quantity: Number(p.min_stock) * 3 - Number(p.stock_qty), cost_minor: p.cost_minor });
			}
		}, { success: `${byOutlet.size} draf pesanan restok dibuat untuk ${low.length} produk; periksa lalu kirim ke pemasok.` });
	}
</script>

<PageHeader title={view.label} description="Stok berkurang otomatis dari penjualan, bertambah dari pembelian; koreksi hanya lewat stok opname yang tercatat." icon="box" crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: module.label, href: `/demo/admin/modules/${module.code}` }, { label: view.label }]} />

<div class="mb-3 flex flex-wrap gap-2"><label class="sr-only" for="st-outlet">Outlet</label><select id="st-outlet" bind:value={outletId} class="min-h-11 min-w-0 flex-1 rounded-md border border-slate-300 bg-white px-3 text-sm sm:flex-none"><option value="">Semua outlet</option>{#each outlets as o (o.id)}<option value={o.id}>{o.name}</option>{/each}</select></div>

<QueryView {query} skeleton="table" emptyTitle="Belum ada produk" emptyDescription="Tambahkan produk di menu Produk & harga.">
	{#snippet children(products)}
		<div class="mb-3 grid gap-3 sm:grid-cols-4">
			<StatCard label="Produk aktif" value={String(products.length)} icon="tag" />
			<StatCard label="Habis" value={String(products.filter((p) => level(p) === "Habis").length)} icon="x-circle" tone="danger" />
			<StatCard label="Menipis" value={String(products.filter((p) => level(p) === "Menipis").length)} icon="alert" tone="warning" />
			<StatCard label="Nilai persediaan (HPP)" value={rupiah(products.reduce((n, p) => n + Math.max(0, Number(p.stock_qty)) * Number(p.cost_minor), 0))} icon="wallet" />
		</div>
		<Tabs tabs={[{ key: "", label: "Semua" }, { key: "Habis", label: "Habis" }, { key: "Menipis", label: "Menipis" }, { key: "Aman", label: "Aman" }]} active={filter} onChange={(k) => (filter = k)} />
		{#if demo.can("STORE_MANAGE") && products.some((p) => level(p) !== "Aman")}<div class="mb-2"><Button size="sm" icon="package" onclick={() => restock(products)}>Buat pesanan restok untuk stok menipis</Button></div>{/if}
		<ul class="divide-y divide-slate-100 rounded-lg border border-slate-200 bg-white">
			{#each products.filter((p) => !filter || level(p) === filter) as p (p.id)}
				<li class="flex flex-wrap items-center gap-3 px-3 py-2.5 sm:px-4">
					<span class="min-w-0 flex-1"><a href="/demo/admin/modules/{module.code}/produk/{p.id}" class="block truncate text-sm font-medium hover:text-teal-800">{p.name}</a><span class="block text-xs text-slate-500">{p.sku} · {db.get("pos_outlets", p.outlet_id)?.name} · min {p.min_stock}</span></span>
					<span class="text-right text-sm tabular-nums"><b>{p.stock_qty}</b> {String(p.unit).toLowerCase()}</span>
					<StatusBadge value={level(p)} tone={level(p) === "Habis" ? "danger" : level(p) === "Menipis" ? "warning" : "success"} />
					{#if adjust && demo.can("STORE_MANAGE")}<Button size="sm" variant="ghost" onclick={() => { target = [p]; action = adjust; }}>Opname</Button>{/if}
				</li>
			{/each}
		</ul>
	{/snippet}
</QueryView>
<ActionDialog table="pos_products" rows={target} {action} onClose={() => (action = null)} />
