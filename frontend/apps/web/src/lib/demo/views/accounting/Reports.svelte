<script lang="ts">
	// Laporan keuangan dari jurnal terposting: posisi keuangan, aktivitas (laba/rugi), buku besar.
	import { dateId, rupiah } from "../../core/format";
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { scoped } from "../../data/scope";
	import { demo } from "../../state/demo.svelte";
	import { ApiError, createQuery } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import Tabs from "../../ui/Tabs.svelte";
	import type { CustomViewProps } from "../index";

	const { module, view }: CustomViewProps = $props();
	let tab = $state("posisi");
	let accountId = $state("");

	const query = createQuery(() => {
		if (!demo.can("FINANCE_READ")) throw new ApiError(403, "PERMISSION_DENIED", "Laporan keuangan memerlukan izin FINANCE_READ.");
		const posted = new Set(scoped("mod_journals", (j) => j.status === "POSTED").map((j) => j.id));
		const lines = db.where("mod_journal_lines", (l) => posted.has(String(l.journal_id)));
		const accounts = scoped("mod_accounts");
		const balance = (a: Row) => {
			const ls = lines.filter((l) => l.account_id === a.id);
			const debit = ls.reduce((s, l) => s + Number(l.debit_minor), 0);
			const credit = ls.reduce((s, l) => s + Number(l.credit_minor), 0);
			return a.category === "ASSET" || a.category === "EXPENSE" ? debit - credit : credit - debit;
		};
		const rows = accounts.map((a) => ({ account: a, balance: balance(a) }));
		return { rows, lines, accounts };
	});

	function sum(rows: { account: Row; balance: number }[], cat: string): number {
		return rows.filter((r) => r.account.category === cat).reduce((s, r) => s + r.balance, 0);
	}
</script>

<PageHeader title={view.label} description="Disusun dari jurnal berstatus Diposting (ISAK 35: aset neto tanpa/dengan pembatasan)." icon="chart" crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: module.label, href: `/demo/admin/modules/${module.code}` }, { label: view.label }]}>
	{#snippet actions()}<Button icon="printer" onclick={() => window.print()}>Cetak</Button>{/snippet}
</PageHeader>

<Tabs tabs={[{ key: "posisi", label: "Posisi keuangan" }, { key: "aktivitas", label: "Aktivitas (laba/rugi)" }, { key: "bukubesar", label: "Buku besar" }]} active={tab} onChange={(k) => (tab = k)} />

<QueryView {query} skeleton="table">
	{#snippet children(d)}
		{#if tab === "posisi"}
			{@const assets = sum(d.rows, "ASSET")}
			{@const liab = sum(d.rows, "LIABILITY")}
			{@const equity = sum(d.rows, "EQUITY") + sum(d.rows, "REVENUE") - sum(d.rows, "EXPENSE")}
			<div class="grid gap-4 lg:grid-cols-2">
				{#each [["Aset", ["ASSET"]], ["Kewajiban & aset neto", ["LIABILITY", "EQUITY"]]] as [title, cats]}
					<section class="rounded-lg border border-slate-200 bg-white p-4">
						<h2 class="text-sm font-semibold text-slate-900">{title}</h2>
						<table class="mt-3 w-full text-sm">
							<tbody>
								{#each d.rows.filter((r) => (cats as string[]).includes(String(r.account.category))) as r (r.account.id)}
									<tr class="border-b border-slate-100"><td class="py-1.5 font-mono text-xs text-slate-500">{r.account.code}</td><td class="py-1.5">{r.account.name}</td><td class="py-1.5 text-right tabular-nums">{rupiah(r.balance)}</td></tr>
								{/each}
								{#if title !== "Aset"}<tr class="border-b border-slate-100"><td></td><td class="py-1.5 italic">Surplus (defisit) berjalan</td><td class="py-1.5 text-right tabular-nums">{rupiah(sum(d.rows, "REVENUE") - sum(d.rows, "EXPENSE"))}</td></tr>{/if}
							</tbody>
							<tfoot><tr><td></td><td class="pt-2 font-semibold">Total</td><td class="pt-2 text-right font-semibold tabular-nums">{rupiah(title === "Aset" ? assets : liab + equity)}</td></tr></tfoot>
						</table>
					</section>
				{/each}
			</div>
			<div class="mt-4">
				{#if assets === liab + equity}<Banner tone="success" title="Seimbang">Total aset sama dengan kewajiban + aset neto.</Banner>{:else}<Banner tone="danger" title="Tidak seimbang">Selisih {rupiah(assets - liab - equity)}; periksa jurnal draf atau akun tanpa kategori.</Banner>{/if}
			</div>
		{:else if tab === "aktivitas"}
			<section class="rounded-lg border border-slate-200 bg-white p-4">
				<table class="w-full text-sm">
					<thead class="text-left text-xs text-slate-500"><tr><th class="py-1">Akun</th><th class="py-1 text-right">Jumlah</th></tr></thead>
					<tbody>
						<tr><td colspan="2" class="pt-2 font-semibold">Pendapatan</td></tr>
						{#each d.rows.filter((r) => r.account.category === "REVENUE") as r (r.account.id)}<tr class="border-b border-slate-100"><td class="py-1.5 pl-3">{r.account.name}</td><td class="text-right tabular-nums">{rupiah(r.balance)}</td></tr>{/each}
						<tr><td colspan="2" class="pt-3 font-semibold">Beban</td></tr>
						{#each d.rows.filter((r) => r.account.category === "EXPENSE") as r (r.account.id)}<tr class="border-b border-slate-100"><td class="py-1.5 pl-3">{r.account.name}</td><td class="text-right tabular-nums">({rupiah(r.balance)})</td></tr>{/each}
					</tbody>
					<tfoot><tr><td class="pt-3 font-semibold">Surplus (defisit)</td><td class="pt-3 text-right font-semibold tabular-nums">{rupiah(sum(d.rows, "REVENUE") - sum(d.rows, "EXPENSE"))}</td></tr></tfoot>
				</table>
			</section>
		{:else}
			<label class="mb-3 block max-w-md text-sm"><span class="mb-1 block font-medium">Akun</span>
				<select bind:value={accountId} class="min-h-11 w-full rounded-md border border-slate-300 px-3 text-sm"><option value="">— Pilih akun —</option>{#each d.accounts as a (a.id)}<option value={a.id}>{a.code} {a.name}</option>{/each}</select>
			</label>
			{#if accountId}
				{@const ls = d.lines.filter((l) => l.account_id === accountId)}
				<section class="overflow-x-auto rounded-lg border border-slate-200 bg-white">
					<table class="w-full min-w-[560px] text-sm">
						<thead class="bg-slate-50 text-left text-xs text-slate-600"><tr><th class="px-3 py-2">Tanggal</th><th class="px-3 py-2">Jurnal</th><th class="px-3 py-2 text-right">Debit</th><th class="px-3 py-2 text-right">Kredit</th></tr></thead>
						<tbody>
							{#each ls as l (l.id)}{@const j = db.get("mod_journals", l.journal_id)}<tr class="border-t border-slate-100"><td class="px-3 py-2">{dateId(j?.journal_date ?? j?.created_at)}</td><td class="px-3 py-2"><a class="text-teal-800 hover:underline" href="/demo/admin/modules/accounting/jurnal/{j?.id}">{j?.journal_number}</a> <span class="text-slate-500">{j?.description}</span></td><td class="px-3 py-2 text-right tabular-nums">{Number(l.debit_minor) ? rupiah(l.debit_minor) : ""}</td><td class="px-3 py-2 text-right tabular-nums">{Number(l.credit_minor) ? rupiah(l.credit_minor) : ""}</td></tr>{:else}<tr><td colspan="4" class="px-3 py-8 text-center text-slate-600">Belum ada mutasi pada akun ini.</td></tr>{/each}
						</tbody>
					</table>
				</section>
			{:else}
				<p class="text-sm text-slate-600">Pilih akun untuk melihat mutasinya.</p>
			{/if}
		{/if}
	{/snippet}
</QueryView>
