<script lang="ts">
	// Laporan toko: omzet, transaksi, rata-rata belanja, HPP & laba kotor per outlet, metode bayar,
	// produk terlaris, penjualan harian, serta setoran shift ke bendahara.
	import { rupiah } from "../../core/format";
	import { enumLabel } from "../../core/labels";
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { scoped } from "../../data/scope";
	import { demo } from "../../state/demo.svelte";
	import { ApiError, createQuery } from "../../state/query.svelte";
	import BarChart from "../../ui/BarChart.svelte";
	import Button from "../../ui/Button.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatCard from "../../ui/StatCard.svelte";
	import type { CustomViewProps } from "../index";

	const { module, view }: CustomViewProps = $props();
	const query = createQuery(() => {
		if (!demo.can(["STORE_MANAGE", "FINANCE_READ"])) throw new ApiError(403, "PERMISSION_DENIED", "Laporan toko untuk pengelola toko dan bendahara.");
		const sales = scoped("mod_pos_sales", (s) => s.status !== "VOIDED");
		const items = db.where("mod_pos_sale_items", (i) => sales.some((s) => s.id === i.sale_id));
		const cost = (i: Row) => Number(db.get("pos_products", i.product_id)?.cost_minor ?? Number(i.price_minor) * 0.75) * Number(i.quantity);
		const outlets = scoped("pos_outlets").map((o) => {
			const os = sales.filter((s) => s.outlet_id === o.id);
			const oi = items.filter((i) => os.some((s) => s.id === i.sale_id));
			const revenue = os.reduce((n, s) => n + Number(s.total_minor), 0);
			const hpp = oi.reduce((n, i) => n + cost(i), 0);
			return { o, count: os.length, revenue, hpp, margin: revenue - hpp };
		});
		const products = new Map<string, { name: string; qty: number; revenue: number }>();
		for (const i of items) {
			const key = String(i.item_name);
			const cur = products.get(key) ?? { name: key, qty: 0, revenue: 0 };
			cur.qty += Number(i.quantity);
			cur.revenue += Number(i.quantity) * Number(i.price_minor);
			products.set(key, cur);
		}
		const days = new Map<string, number>();
		for (const s of sales) days.set(String(s.created_at).slice(5, 10), (days.get(String(s.created_at).slice(5, 10)) ?? 0) + Number(s.total_minor));
		const methods = ["CASH", "QRIS", "WALLET_CARD", "WALLET_FINGERPRINT"].map((m) => ({ label: enumLabel(m), value: sales.filter((s) => s.payment_method === m).reduce((n, s) => n + Number(s.total_minor), 0) / 100 }));
		const shifts = scoped("pos_shifts");
		return { sales, outlets, top: [...products.values()].sort((a, b) => b.revenue - a.revenue).slice(0, 8), days: [...days.entries()].sort().map(([label, value]) => ({ label, value: value / 100 })), methods, shifts };
	});
</script>

<PageHeader title={view.label} description="Kinerja toko lembaga aktif. Laba kotor = penjualan − HPP; uang tunai disetor ke bendahara per shift." icon="bar-chart" crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: module.label, href: `/demo/admin/modules/${module.code}` }, { label: view.label }]}>
	{#snippet actions()}<Button icon="printer" onclick={() => window.print()}>Cetak</Button>{/snippet}
</PageHeader>

<QueryView {query} skeleton="stats">
	{#snippet children(d)}
		{@const revenue = d.outlets.reduce((n, o) => n + o.revenue, 0)}
		{@const margin = d.outlets.reduce((n, o) => n + o.margin, 0)}
		<div class="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
			<StatCard label="Omzet" value={rupiah(revenue)} icon="banknote" />
			<StatCard label="Transaksi" value={String(d.sales.length)} icon="receipt" hint="Rata-rata {rupiah(d.sales.length ? Math.round(revenue / d.sales.length) : 0)}" />
			<StatCard label="Laba kotor" value={rupiah(margin)} icon="chart" tone="success" hint="Margin {revenue ? Math.round((margin / revenue) * 100) : 0}%" />
			<StatCard label="Setoran menunggu verifikasi" value={String(d.shifts.filter((s) => s.status === "DEPOSITED").length)} icon="clock" tone="warning" href="/demo/admin/modules/{module.code}/shift" />
		</div>
		<div class="mt-4 grid gap-4 lg:grid-cols-2">
			<section class="rounded-lg border border-slate-200 bg-white p-4"><h2 class="mb-3 text-sm font-semibold">Penjualan harian (Rp)</h2><BarChart data={d.days} title="Penjualan harian" format={(v) => `${Math.round(v / 1000)} rb`} /></section>
			<section class="rounded-lg border border-slate-200 bg-white p-4"><h2 class="mb-3 text-sm font-semibold">Metode bayar (Rp)</h2><BarChart data={d.methods} title="Metode bayar" horizontal format={(v) => rupiah(v * 100)} /></section>
			<section class="rounded-lg border border-slate-200 bg-white p-4">
				<h2 class="text-sm font-semibold">Per outlet</h2>
				<div class="mt-2 overflow-x-auto"><table class="w-full min-w-[440px] text-sm"><thead class="text-left text-xs text-slate-500"><tr><th class="py-1.5">Outlet</th><th class="text-right">Trx</th><th class="text-right">Omzet</th><th class="text-right">Laba kotor</th></tr></thead><tbody>{#each d.outlets as o (o.o.id)}<tr class="border-t border-slate-100"><td class="py-1.5">{o.o.name}</td><td class="text-right">{o.count}</td><td class="text-right tabular-nums">{rupiah(o.revenue)}</td><td class="text-right tabular-nums">{rupiah(o.margin)}</td></tr>{/each}</tbody></table></div>
			</section>
			<section class="rounded-lg border border-slate-200 bg-white p-4">
				<h2 class="text-sm font-semibold">Produk terlaris</h2>
				<ol class="mt-2 space-y-1 text-sm">{#each d.top as t, i (t.name)}<li class="flex justify-between gap-2"><span class="min-w-0 truncate">{i + 1}. {t.name}</span><span class="shrink-0 tabular-nums text-slate-600">{t.qty} · {rupiah(t.revenue)}</span></li>{/each}</ol>
			</section>
		</div>
	{/snippet}
</QueryView>
