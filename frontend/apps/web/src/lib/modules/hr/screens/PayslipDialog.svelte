<script lang="ts">
// One payslip on the letterhead, for the finance office and for the employee's own portal.
import { onMount } from "svelte";
import { session } from "#lib";
import {
	relationLabel,
	relationPending,
} from "../../../app/data/relationLabels.svelte";
import { everyPage } from "../../../app/shell/pages";
import { loadPrintProfile } from "../../../print/loadProfile";
import PrintSheet from "../../../print/PrintSheet.svelte";
import { defaultProfile, resolveLayout } from "../../../print/profile";
import { terbilang } from "../../../print/terbilang";
import { dateId, periodLabel, rupiah } from "../../../shared/core/format";
import type { Row } from "../../../shared/core/index";
import { Banner, Button, Dialog } from "../../../shared/ui/index";
import { payslipText } from "../payslip";

const { row, onClose }: { row: Row; onClose: () => void; base?: string } =
	$props();

/** Monthly periods, so decades of them. */
const MAX_RUNS = 500;

/** The portal lists posted slips of the employee alone and carries the period along. */
const own = $derived(typeof row.period === "string");
let run = $state<Row | null>(null);
let error = $state<string | null>(null);
let profile = $state(defaultProfile());

const layout = $derived(resolveLayout(profile, "general"));
const slip = $derived(payslipText(row));
const period = $derived(own ? row.period : run?.period);
const draft = $derived(!own && run?.status !== "POSTED");
const naming = $derived(!own && relationPending("mod_employees", row.employee_id));
const employee = $derived(
	(own ? session.userName : relationLabel("mod_employees", row.employee_id)) ??
		"-",
);

async function load() {
	error = null;
	if (own) return;
	try {
		// One period cannot be asked for by the finance role, the list of periods can.
		const { items } = await everyPage<Row>(async (cursor) => {
			const body = await session.client.apiList<{
				data?: Row[];
				meta?: { next_cursor?: string | null };
			}>("/payroll/runs", `limit=100${cursor ? `&cursor=${cursor}` : ""}`);
			return { items: body.data ?? [], next: body.meta?.next_cursor };
		}, MAX_RUNS);
		run = items.find((item) => item.id === row.run_id) ?? null;
		if (!run) error = "Periode gaji slip ini tidak ditemukan.";
	} catch (e) {
		error = e instanceof Error ? e.message : "Periode gaji gagal dimuat.";
	}
}

onMount(async () => {
	void load();
	profile = await loadPrintProfile();
});
</script>

<Dialog
	open
	title="Cetak slip gaji"
	description="Untuk menyimpan sebagai PDF, pilih Simpan sebagai PDF di jendela cetak."
	size="lg"
	{onClose}
>
	<div class="space-y-4">
		{#if error}
			<Banner tone="danger" title="Slip belum bisa ditampilkan">
				{error}
				{#snippet actions()}<Button onclick={() => void load()}>Coba lagi</Button>{/snippet}
			</Banner>
		{:else if !period || naming}
			<p class="py-10 text-center text-sm text-slate-600" role="status">Memuat slip…</p>
		{:else}
			{#if draft}
				<Banner tone="warning">Periode ini belum diposting, jadi slip tercetak dengan tanda "Draf".</Banner>
			{/if}
			<PrintSheet {layout} label="Slip gaji {employee}">
				<div class="title">
					<h3>SLIP GAJI{draft ? " (DRAF)" : ""}</h3>
					<div>Periode {periodLabel(period)}</div>
				</div>
				<p>Nama: <strong>{employee}</strong></p>
				<table class="amounts">
					<tbody>
						<tr><th colspan="2">Penghasilan</th></tr>
						{#each slip.earnings as line (line.label)}
							<tr><td>{line.label}</td><td class="money">{rupiah(line.minor)}</td></tr>
						{/each}
						<tr class="sum"><td>Jumlah penghasilan</td><td class="money">{rupiah(slip.gross)}</td></tr>
						<tr><th colspan="2">Potongan</th></tr>
						{#each slip.deductions as line (line.label)}
							<tr><td>{line.label}</td><td class="money">{rupiah(line.minor)}</td></tr>
						{/each}
						<tr class="sum"><td>Jumlah potongan</td><td class="money">{rupiah(slip.deducted)}</td></tr>
						<tr class="net"><td>Gaji bersih</td><td class="money">{rupiah(slip.net)}</td></tr>
					</tbody>
				</table>
				<p>Terbilang: <em>{terbilang(slip.net)}</em></p>
				{#if slip.employerBpjs || slip.alphaDays}
					<p class="note">
						{#if slip.employerBpjs}BPJS yang dibayar lembaga: {rupiah(slip.employerBpjs)}, di luar gaji.{/if}
						{#if slip.alphaDays}Hari alfa: {slip.alphaDays}.{/if}
					</p>
				{/if}
				<div class="sign">
					<div>{layout.place ? `${layout.place}, ` : ""}{dateId(new Date().toISOString(), "long")}</div>
					<div>Bagian Keuangan,</div>
				</div>
			</PrintSheet>
		{/if}
	</div>
	{#snippet footer()}
		<Button onclick={onClose}>Tutup</Button>
		{#if period && !naming && !error}<Button variant="primary" icon="printer" onclick={() => window.print()}>Cetak atau simpan PDF</Button>{/if}
	{/snippet}
</Dialog>

<style>
	.title {
		text-align: center;
		margin-bottom: 5mm;
	}
	.title h3 {
		margin: 0;
	}
	.amounts {
		margin-bottom: 4mm;
	}
	th {
		text-align: left;
		padding: 2.5mm 0 1mm;
	}
	td {
		padding: 0.6mm 0;
	}
	.money {
		text-align: right;
		white-space: nowrap;
		font-variant-numeric: tabular-nums;
	}
	.sum td {
		border-top: 0.2mm solid #000;
		font-weight: 700;
	}
	.net td {
		border-block: 0.5mm solid #000;
		padding-block: 1.5mm;
		font-weight: 700;
	}
	.note {
		font-size: 0.85em;
	}
	.sign {
		margin: 8mm 0 0 auto;
		width: 65mm;
		height: 34mm;
		border-bottom: 0.2mm solid #000;
		break-inside: avoid;
	}
</style>
