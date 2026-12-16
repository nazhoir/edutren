<script lang="ts">
	import { periodLabel, rupiah } from "../../core/format";
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { createQuery } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import PayslipDoc from "../../widgets/PayslipDoc.svelte";

	const me = db.persona.teacherEmployeeId;
	let selected = $state<Row | null>(null);
	const query = createQuery(() => db.where("mod_payslips", (p) => p.employee_id === me && db.get("mod_payroll_runs", p.run_id)?.status === "POSTED").sort((a, b) => String(db.get("mod_payroll_runs", b.run_id)?.period).localeCompare(String(db.get("mod_payroll_runs", a.run_id)?.period))));
	const draftRun = $derived(db.first("mod_payroll_runs", (r) => r.status === "DRAFT"));
</script>

<PageHeader title="Slip gaji" description="Hanya periode yang sudah diposting bendahara yang tampil." icon="banknote" crumbs={[{ label: "Beranda", href: "/demo/teacher" }, { label: "Slip gaji" }]} />

{#if draftRun}<div class="mb-4"><Banner tone="info">Gaji {periodLabel(draftRun.period)} sedang diproses; slip tampil setelah diposting.</Banner></div>{/if}

<QueryView {query} skeleton="list" emptyTitle="Belum ada slip" emptyDescription="Slip gaji pertama tampil setelah periode diposting.">
	{#snippet children(slips)}
		<div class="grid gap-4 lg:grid-cols-[18rem_1fr]">
			<ul class="space-y-2">
				{#each slips as s (s.id)}
					{@const run = db.get("mod_payroll_runs", s.run_id)}
					<li><button type="button" class="w-full rounded-lg border p-3 text-left {(selected ?? slips[0])?.id === s.id ? 'border-teal-500 bg-teal-50' : 'border-slate-200 bg-white'}" onclick={() => (selected = s)}><span class="block font-medium">{periodLabel(run?.period)}</span><span class="text-sm tabular-nums text-slate-700">{rupiah(s.net_minor)}</span></button></li>
				{/each}
			</ul>
			<div class="space-y-3">
				<div class="flex justify-end print:hidden"><Button icon="printer" onclick={() => window.print()}>Unduh PDF</Button></div>
				<PayslipDoc slip={selected ?? slips[0]!} />
			</div>
		</div>
	{/snippet}
</QueryView>
