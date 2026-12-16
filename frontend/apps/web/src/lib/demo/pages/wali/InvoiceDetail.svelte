<script lang="ts">
	import { dateId, dateTimeId, rupiah } from "../../core/format";
	import { enumLabel } from "../../core/labels";
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { ApiError, createQuery } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";
	import PayDialog from "../../widgets/PayDialog.svelte";
	import { wali } from "./ctx.svelte";

	interface Props {
		id: string;
	}

	const { id }: Props = $props();
	let paying = $state<Row | null>(null);
	const query = createQuery(() => {
		const inv = db.get("mod_invoices", id);
		if (!inv) throw new ApiError(404, "NOT_FOUND", "Tagihan tidak ditemukan.");
		if (!wali.children().some((c) => c.id === inv.student_id)) throw new ApiError(403, "PERMISSION_DENIED", "Tagihan ini bukan milik anak Anda.");
		return inv;
	});
</script>

<QueryView {query} skeleton="detail">
	{#snippet children(inv)}
		{@const rest = Number(inv.total_minor) - Number(inv.paid_minor)}
		<PageHeader title={String(inv.title)} description="{inv.invoice_number} · {db.get('mod_students', inv.student_id)?.full_name}" icon="receipt" crumbs={[{ label: "Beranda", href: "/demo/guardian" }, { label: "Tagihan", href: "/demo/guardian/tagihan" }, { label: String(inv.invoice_number) }]}>
			{#snippet meta()}<StatusBadge value={inv.status} size="md" />{/snippet}
			{#snippet actions()}{#if rest > 0 && (inv.status === "UNPAID" || inv.status === "PARTIAL")}<Button variant="primary" onclick={() => (paying = inv)}>Bayar {rupiah(rest)}</Button>{/if}<Button icon="printer" onclick={() => window.print()}>Cetak</Button>{/snippet}
		</PageHeader>
		{#if inv.status === "VOID"}<div class="mb-3"><Banner tone="neutral" title="Tagihan dibatalkan">{inv.void_reason}</Banner></div>{:else if inv.status === "CREDITED"}<div class="mb-3"><Banner tone="info">Pembayaran dikembalikan lewat credit note (lihat riwayat).</Banner></div>{/if}
		<div class="grid gap-4 lg:grid-cols-2">
			<section class="rounded-lg border border-slate-200 bg-white p-4">
				<h2 class="text-sm font-semibold">Rincian</h2>
				<table class="mt-2 w-full text-sm"><tbody>
					{#each db.where("mod_invoice_ledgers", (l) => l.invoice_id === inv.id) as l (l.id)}<tr class="border-t border-slate-100"><td class="py-2">{l.label}</td><td class="py-2 text-right tabular-nums">{rupiah(l.amount_minor)}</td></tr>{/each}
					<tr class="border-t-2 border-slate-300 font-semibold"><td class="py-2">Total</td><td class="py-2 text-right tabular-nums">{rupiah(inv.total_minor)}</td></tr>
					<tr><td class="py-1 text-slate-600">Terbayar</td><td class="py-1 text-right tabular-nums text-emerald-700">{rupiah(inv.paid_minor)}</td></tr>
					<tr class="font-semibold"><td class="py-1">Sisa</td><td class="py-1 text-right tabular-nums">{rupiah(Math.max(0, rest))}</td></tr>
				</tbody></table>
				<p class="mt-2 text-xs text-slate-500">Jatuh tempo {dateId(inv.due_on)}</p>
			</section>
			<section class="rounded-lg border border-slate-200 bg-white p-4">
				<h2 class="text-sm font-semibold">Riwayat pembayaran</h2>
				<ul class="mt-2 divide-y divide-slate-100 text-sm">
					{#each db.where("mod_invoice_payments", (p) => p.invoice_id === inv.id) as p (p.id)}<li class="flex justify-between py-2"><span>{enumLabel(p.channel)} · {dateTimeId(p.paid_at)}</span><span class="tabular-nums">{rupiah(p.amount_minor)}</span></li>{:else}<li class="py-2 text-slate-500">Belum ada pembayaran.</li>{/each}
					{#each db.where("mod_invoice_adjustments", (a) => a.invoice_id === inv.id) as a (a.id)}<li class="flex justify-between py-2 text-slate-600"><span>{enumLabel(a.kind)} · {enumLabel(a.status)}</span><span class="tabular-nums">{a.amount_minor ? rupiah(a.amount_minor) : "—"}</span></li>{/each}
				</ul>
			</section>
		</div>
		<PayDialog invoice={paying} onClose={() => (paying = null)} />
	{/snippet}
</QueryView>
