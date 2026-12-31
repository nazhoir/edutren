<script lang="ts">
// Payslip panel for `mod_payslips` (matches `mod_payroll::PayslipRow`).
import { rupiah } from "../../../shared/core/format";
import type { Row } from "../../../shared/core/index";
import { Button, StatusBadge } from "../../../shared/ui/index";
import PayslipDialog from "../screens/PayslipDialog.svelte";

const { row }: { code: string; viewKey: string; row: Row } = $props();
let printing = $state(false);
const baseMinor = $derived(Number(row.base_minor ?? 0));
const expensesMinor = $derived(Number(row.expenses_minor ?? 0));
const bpjsEmployee = $derived(Number(row.employee_bpjs_minor ?? 0));
const bpjsEmployer = $derived(Number(row.employer_bpjs_minor ?? 0));
const pph21 = $derived(Number(row.pph21_minor ?? 0));
const gross = $derived(Number(row.gross_minor ?? baseMinor + expensesMinor));
const deduction = $derived(bpjsEmployee + pph21);
const net = $derived(Number(row.net_minor ?? gross - deduction));
const teachingHours = $derived(Number(row.teaching_hours ?? 0));
const substituteHours = $derived(Number(row.substitute_hours ?? 0));
const alphaDays = $derived(Number(row.alpha_days ?? 0));
</script>

<section class="space-y-3 rounded-xl border border-slate-200 bg-white p-4">
	<div class="flex flex-wrap items-center justify-between gap-2">
		<div>
			<h2 class="text-base font-semibold text-slate-900">Ringkasan slip gaji</h2>
			<p class="text-xs text-slate-600">Rincian gaji pokok, jam mengajar, potongan BPJS &amp; PPh 21, serta gaji bersih.</p>
		</div>
		<div class="flex items-center gap-2">
			{#if row.status}<StatusBadge value={String(row.status)} />{/if}
			<Button size="sm" variant="secondary" icon="printer" onclick={() => (printing = true)}>Cetak slip</Button>
		</div>
	</div>
	<dl class="grid gap-3 rounded-lg bg-slate-50 p-4 text-sm sm:grid-cols-3">
		<div><dt class="text-xs text-slate-500">Gaji pokok</dt><dd class="font-medium text-slate-900 tabular-nums">{rupiah(baseMinor)}</dd></div>
		<div><dt class="text-xs text-slate-500">Penggantian biaya</dt><dd class="font-medium text-slate-900 tabular-nums">{rupiah(expensesMinor)}</dd></div>
		<div><dt class="text-xs text-slate-500">Penghasilan bruto</dt><dd class="font-semibold text-slate-900 tabular-nums">{rupiah(gross)}</dd></div>
		<div><dt class="text-xs text-slate-500">BPJS karyawan</dt><dd class="font-medium text-rose-700 tabular-nums">{bpjsEmployee ? `− ${rupiah(bpjsEmployee)}` : rupiah(0)}</dd></div>
		<div><dt class="text-xs text-slate-500">PPh 21</dt><dd class="font-medium text-rose-700 tabular-nums">{pph21 ? `− ${rupiah(pph21)}` : rupiah(0)}</dd></div>
		<div><dt class="text-xs text-slate-500">Gaji bersih (THP)</dt><dd class="text-lg font-bold text-teal-900 tabular-nums">{rupiah(net)}</dd></div>
	</dl>
	<div class="flex flex-wrap gap-x-6 gap-y-1 text-xs text-slate-600">
		<span>Jam mengajar: <strong class="text-slate-900">{teachingHours}</strong></span>
		<span>Jam pengganti: <strong class="text-slate-900">{substituteHours}</strong></span>
		<span>Hari alfa: <strong class="text-slate-900">{alphaDays}</strong></span>
		<span>BPJS pemberi kerja: <strong class="text-slate-900 tabular-nums">{rupiah(bpjsEmployer)}</strong></span>
	</div>
</section>

{#if printing}<PayslipDialog {row} onClose={() => (printing = false)} />{/if}
