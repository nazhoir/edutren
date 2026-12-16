<script lang="ts">
	import { periodLabel, rupiah } from "../../core/format";
	import { db } from "../../data/db.svelte";
	import Banner from "../../ui/Banner.svelte";
	import StatCard from "../../ui/StatCard.svelte";
	import type { PanelProps } from "./index";

	const { row }: PanelProps = $props();
	const slips = $derived(db.where("mod_payslips", (p) => p.run_id === row.id));
	const sum = (k: string) => slips.reduce((s, p) => s + Number(p[k]), 0);
	const claims = $derived(db.count("mod_expense_claims", (c) => c.status === "APPROVED"));
</script>

<div class="space-y-4">
	<div class="grid gap-3 sm:grid-cols-4">
		<StatCard label="Pegawai" value={String(slips.length)} icon="users" />
		<StatCard label="Bruto" value={rupiah(sum("gross_minor"))} icon="banknote" tone="info" />
		<StatCard label="PPh 21" value={rupiah(sum("pph21_minor"))} icon="receipt" tone="warning" />
		<StatCard label="Neto dibayar" value={rupiah(sum("net_minor"))} icon="wallet" tone="success" />
	</div>
	<section class="rounded-lg border border-slate-200 bg-white p-4">
		<h3 class="text-sm font-semibold">Periksa sebelum posting — {periodLabel(row.period)}</h3>
		<ul class="mt-2 space-y-1.5 text-sm">
			<li>✔ Cutoff {row.cutoff_date ?? "—"}: presensi, cuti, dan jam pengganti setelah tanggal ini masuk periode berikutnya.</li>
			<li>{claims ? "•" : "✔"} Klaim biaya disetujui yang belum diganti: {claims}{claims ? " (akan masuk slip bila dipilih Ganti lewat gaji)" : ""}.</li>
			<li>✔ BPJS pemberi kerja dihitung {rupiah(sum("employer_bpjs_minor"))} (tidak memotong neto).</li>
		</ul>
	</section>
	{#if row.status === "POSTED"}<Banner tone="success" title="Periode terposting">Slip terkunci dan dapat dilihat pegawai di Ruang guru › Slip gaji.</Banner>{:else}<Banner tone="info">Periode masih draf: slip dapat dihitung ulang. Posting mengunci semua slip.</Banner>{/if}
</div>
