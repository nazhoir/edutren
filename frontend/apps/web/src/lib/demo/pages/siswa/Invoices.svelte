<script lang="ts">
	// Tagihan milik siswa (baca saja; pembayaran oleh wali). Menampilkan nomor VA untuk dibayar di bank.
	import { dateId, rupiah } from "../../core/format";
	import { db } from "../../data/db.svelte";
	import { createQuery } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";

	const query = createQuery(() => db.where("mod_invoices", (i) => i.student_id === db.persona.studentId).sort((a, b) => String(b.created_at).localeCompare(String(a.created_at))));
</script>

<PageHeader title="Tagihan" description="Pembayaran dilakukan wali lewat portal wali, VA, QRIS, atau loket TU." icon="receipt" crumbs={[{ label: "Beranda", href: "/demo/student" }, { label: "Tagihan" }]} />
<QueryView {query} skeleton="list" emptyTitle="Tidak ada tagihan" emptyDescription="Belum ada tagihan atas nama Anda.">
	{#snippet children(rows)}
		{@const due = rows.filter((r) => r.status === "UNPAID" || r.status === "PARTIAL").reduce((s, r) => s + Number(r.total_minor) - Number(r.paid_minor), 0)}
		{#if due}<div class="mb-3"><Banner tone="warning" title="Sisa tagihan {rupiah(due)}">Sampaikan ke orang tua/wali. VA pribadi: 8808 1203 4567 8901 (BSI).</Banner></div>{:else}<div class="mb-3"><Banner tone="success">Semua tagihan lunas. Terima kasih!</Banner></div>{/if}
		<ul class="divide-y divide-slate-100 rounded-lg border border-slate-200 bg-white">
			{#each rows as i (i.id)}
				<li class="flex flex-wrap items-center gap-3 px-4 py-3 text-sm"><span class="min-w-0 flex-1"><span class="block font-medium">{i.title}</span><span class="text-xs text-slate-500">{i.invoice_number} · jatuh tempo {dateId(i.due_on)}</span></span><span class="tabular-nums">{rupiah(i.total_minor)}</span><StatusBadge value={i.status} /></li>
			{/each}
		</ul>
	{/snippet}
</QueryView>
