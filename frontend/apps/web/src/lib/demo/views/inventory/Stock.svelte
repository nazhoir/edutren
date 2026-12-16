<script lang="ts">
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { scoped } from "../../data/scope";
	import { actionsFor, type RowAction } from "../../data/workflows";
	import { demo } from "../../state/demo.svelte";
	import { ApiError, createQuery } from "../../state/query.svelte";
	import ActionDialog from "../../ui/ActionDialog.svelte";
	import Button from "../../ui/Button.svelte";
	import EmptyState from "../../ui/EmptyState.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";
	import type { CustomViewProps } from "../index";

	const { module, view }: CustomViewProps = $props();
	let warehouse = $state("");
	let onlyLow = $state(false);
	let dialog = $state<RowAction | null>(null);
	let target = $state<Row[]>([]);
	const adjust = actionsFor("mod_inventory_stock").find((a) => a.key === "adjust") ?? null;

	const query = createQuery(() => {
		if (!demo.can("FINANCE_READ")) throw new ApiError(403, "PERMISSION_DENIED", "Saldo stok memerlukan izin FINANCE_READ.");
		return db
			.all("mod_inventory_stock")
			.map((s) => ({ stock: s, item: db.get("mod_inventory_items", s.item_id) }))
			.filter((x) => x.item && (!warehouse || x.item.warehouse_id === warehouse) && (!onlyLow || Number(x.stock.quantity) < 10))
			.sort((a, b) => Number(a.stock.quantity) - Number(b.stock.quantity));
	});
	const level = (q: number) => (q === 0 ? { v: "LOST", l: "Habis", tone: "danger" as const } : q < 10 ? { v: "PENDING", l: "Menipis", tone: "warning" as const } : { v: "AVAILABLE", l: "Aman", tone: "success" as const });
</script>

<PageHeader title={view.label} description="Stok berkurang otomatis dari penjualan kasir; penyesuaian wajib beralasan dan tercatat." icon="box" crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: module.label, href: `/demo/admin/modules/${module.code}` }, { label: view.label }]}>
	{#snippet actions()}<Button icon="package" href="/demo/admin/modules/inventory/barang">Kelola barang</Button>{/snippet}
</PageHeader>

<div class="mb-3 flex flex-wrap gap-2">
	<label class="sr-only" for="st-wh">Gudang</label>
	<select id="st-wh" bind:value={warehouse} class="min-h-11 rounded-md border border-slate-300 bg-white px-3 text-sm"><option value="">Semua gudang</option>{#each scoped("mod_inventory_warehouses") as w (w.id)}<option value={w.id}>{w.name}</option>{/each}</select>
	<label class="flex min-h-11 items-center gap-2 rounded-md border border-slate-300 bg-white px-3 text-sm"><input type="checkbox" bind:checked={onlyLow} class="size-4 accent-teal-700" />Hanya stok menipis/habis</label>
</div>

<QueryView {query} skeleton="table">
	{#snippet empty()}<EmptyState icon="box" title="Tidak ada barang" description="Tidak ada barang pada gudang/filter ini." />{/snippet}
	{#snippet children(rows)}
		<div class="overflow-x-auto rounded-lg border border-slate-200 bg-white">
			<table class="w-full min-w-[620px] text-sm">
				<caption class="sr-only">Saldo stok</caption>
				<thead class="bg-slate-50 text-left text-xs font-semibold text-slate-600 uppercase"><tr><th class="px-3 py-2.5">SKU</th><th class="px-3 py-2.5">Barang</th><th class="px-3 py-2.5">Gudang</th><th class="px-3 py-2.5 text-right">Stok</th><th class="px-3 py-2.5">Status</th><th class="px-3 py-2.5"><span class="sr-only">Aksi</span></th></tr></thead>
				<tbody>
					{#each rows as { stock, item } (stock.id)}
						{@const lv = level(Number(stock.quantity))}
						<tr class="border-t border-slate-100">
							<td class="px-3 py-2.5 font-mono text-xs">{item?.sku}</td>
							<td class="px-3 py-2.5 font-medium">{item?.name}</td>
							<td class="px-3 py-2.5">{db.get("mod_inventory_warehouses", item?.warehouse_id)?.name}</td>
							<td class="px-3 py-2.5 text-right tabular-nums">{stock.quantity} {item?.unit}</td>
							<td class="px-3 py-2.5"><StatusBadge value={lv.v} label={lv.l} tone={lv.tone} /></td>
							<td class="px-3 py-2 text-right">{#if adjust && demo.can("FINANCE_WRITE")}<Button size="sm" variant="subtle" onclick={() => { target = [stock]; dialog = adjust; }}>Sesuaikan</Button>{/if}</td>
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
	{/snippet}
</QueryView>

<ActionDialog table="mod_inventory_stock" rows={target} action={dialog} onClose={() => (dialog = null)} />
