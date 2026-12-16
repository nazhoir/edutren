<script lang="ts">
	import { dateId, rupiah } from "../../core/format";
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { walletOf } from "../../data/scope";
	import { createQuery } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";
	import Tabs from "../../ui/Tabs.svelte";
	import PayDialog from "../../widgets/PayDialog.svelte";
	import { wali } from "./ctx.svelte";

	let tab = $state("open");
	let paying = $state<Row | null>(null);
	const query = createQuery(() => {
		const id = wali.currentId;
		const rows = db.where("mod_invoices", (i) => i.student_id === id).sort((a, b) => String(b.created_at).localeCompare(String(a.created_at)));
		return tab === "open" ? rows.filter((r) => r.status === "UNPAID" || r.status === "PARTIAL") : rows;
	});
	const wallet = $derived(walletOf(wali.currentId));
	const mandate = $derived(db.first("mod_wallet_mandates", (m) => !!m.active && m.wallet_id === wallet?.id));
</script>

<PageHeader title="{wali.category === 'PESANTREN' ? 'Syahriah & tagihan' : 'Tagihan'} {wali.firstName}" description="Bayar lewat virtual account, QRIS, atau dompet anak. Kuitansi dikirim otomatis." icon="receipt" crumbs={[{ label: "Beranda", href: "/demo/guardian" }, { label: "Tagihan" }]} />

{#if mandate}<div class="mb-3"><Banner tone="info" title="Auto-debit aktif">Tagihan baru dibayar otomatis dari dompet anak (maks. {rupiah(mandate.period_limit_minor)}/bulan) bila saldo cukup.</Banner></div>{/if}

<Tabs tabs={[{ key: "open", label: "Belum lunas" }, { key: "all", label: "Semua" }]} active={tab} onChange={(k) => (tab = k)} />

<QueryView {query} skeleton="list">
	{#snippet empty()}
		<div class="rounded-lg border border-emerald-200 bg-emerald-50 p-8 text-center"><p class="text-lg font-semibold text-emerald-900">Semua tagihan lunas 🎉</p><p class="text-sm text-emerald-800">Terima kasih telah membayar tepat waktu.</p></div>
	{/snippet}
	{#snippet children(rows)}
		<ul class="space-y-2">
			{#each rows as i (i.id)}
				{@const rest = Number(i.total_minor) - Number(i.paid_minor)}
				{@const overdue = (i.status === "UNPAID" || i.status === "PARTIAL") && String(i.due_on) < "2026-12-11"}
				<li class="rounded-lg border bg-white p-4 {overdue ? 'border-rose-200' : 'border-slate-200'}">
					<div class="flex flex-wrap items-start justify-between gap-2">
						<a href="/demo/guardian/tagihan/{i.id}" class="min-w-0"><span class="block font-semibold hover:text-teal-800">{i.title}</span><span class="text-xs text-slate-500">{i.invoice_number} · jatuh tempo {dateId(i.due_on)}{overdue ? " · lewat jatuh tempo" : ""}</span></a>
						<StatusBadge value={i.status} />
					</div>
					<div class="mt-2 flex flex-wrap items-center justify-between gap-2">
						<span class="text-sm">{#if i.status === "PARTIAL"}Terbayar {rupiah(i.paid_minor)} · <strong>sisa {rupiah(rest)}</strong>{:else}<strong>{rupiah(i.total_minor)}</strong>{/if}</span>
						{#if rest > 0 && (i.status === "UNPAID" || i.status === "PARTIAL")}<Button variant="primary" size="sm" onclick={() => (paying = i)}>Bayar</Button>{/if}
					</div>
				</li>
			{/each}
		</ul>
	{/snippet}
</QueryView>

<PayDialog invoice={paying} onClose={() => (paying = null)} />
