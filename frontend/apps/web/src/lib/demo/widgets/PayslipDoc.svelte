<script lang="ts">
	import { periodLabel, rupiah } from "../core/format";
	import type { Row } from "../core/types";
	import { db } from "../data/db.svelte";

	interface Props {
		slip: Row;
	}

	const { slip }: Props = $props();
	const employee = $derived(db.get("mod_employees", slip.employee_id));
	const run = $derived(db.get("mod_payroll_runs", slip.run_id));
	const lines = $derived([
		["Gaji pokok", slip.base_minor],
		[`Honor mengajar (${slip.teaching_hours} JP × Rp 35.000)`, Number(slip.teaching_hours) * 35_000_00],
		[`Jam pengganti (${slip.substitute_hours} JP × Rp 50.000)`, Number(slip.substitute_hours) * 50_000_00],
		["Penggantian klaim biaya", slip.expenses_minor],
	] as [string, unknown][]);
</script>

<article class="mx-auto max-w-2xl rounded-lg border border-slate-300 bg-white p-6 text-sm print:border-0">
	<header class="flex items-start justify-between border-b border-slate-200 pb-3">
		<div><p class="text-xs text-slate-500">Yayasan Pendidikan Al-Hikmah</p><h3 class="text-lg font-semibold">Slip gaji {periodLabel(run?.period)}</h3></div>
		<span class="rounded bg-slate-100 px-2 py-1 text-xs">{run?.status === "POSTED" ? "Final" : "Draf (dapat berubah)"}</span>
	</header>
	<dl class="mt-3 grid grid-cols-2 gap-2"><div><dt class="text-xs text-slate-500">Nama</dt><dd class="font-medium">{employee?.full_name}</dd></div><div><dt class="text-xs text-slate-500">Jabatan</dt><dd>{employee?.position}</dd></div></dl>
	<table class="mt-4 w-full"><tbody>
		{#each lines as [label, v]}<tr class="border-t border-slate-100"><td class="py-1.5">{label}</td><td class="py-1.5 text-right tabular-nums">{rupiah(v)}</td></tr>{/each}
		<tr class="border-t border-slate-300 font-semibold"><td class="py-1.5">Penghasilan bruto</td><td class="py-1.5 text-right tabular-nums">{rupiah(slip.gross_minor)}</td></tr>
		<tr class="border-t border-slate-100 text-rose-700"><td class="py-1.5">Potongan PPh 21</td><td class="py-1.5 text-right tabular-nums">−{rupiah(slip.pph21_minor)}</td></tr>
		<tr class="border-t-2 border-slate-400 text-base font-semibold"><td class="py-2">Diterima (neto)</td><td class="py-2 text-right tabular-nums">{rupiah(slip.net_minor)}</td></tr>
	</tbody></table>
	<p class="mt-3 text-xs text-slate-500">BPJS ditanggung pemberi kerja: {rupiah(slip.employer_bpjs_minor)} (tidak memotong gaji). Dokumen ini dihasilkan sistem dan sah tanpa tanda tangan basah.</p>
</article>
