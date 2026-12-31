<script lang="ts">
// Shared detail panel; `panelSpecs.ts` says what each one shows.
import { session } from "#lib";
import { rupiah } from "../../shared/core/format";
import type { ColumnDef, Row } from "../../shared/core/index";
import { periodLabel } from "../../shared/core/format";
import ReportDialog from "../../print/ReportDialog.svelte";
import type { ReportTable } from "../../print/report";
import { SCHEMA } from "../../shared/schema/schema";
import { titleOf } from "../../shared/schema/titles";
import { moduleByCode } from "../../modules/index";
import { Banner, Button } from "../../shared/ui/index";
import ObjectView from "../data/ObjectView.svelte";
import { cellText } from "../data/cellText";
import { liveColumns, typedField } from "../data/form";
import { relationLabel, relationPending } from "../data/relationLabels.svelte";
import { SMART_PANEL_SPECS } from "./panelSpecs";

const { code, viewKey, row }: { code: string; viewKey: string; row: Row } = $props();

const view = $derived(moduleByCode(code)?.views.find((v) => v.key === viewKey));
const spec = $derived(view?.detailPanel ? SMART_PANEL_SPECS[view.detailPanel] : undefined);
const id = $derived(String(row.id ?? ""));
const content = $derived(spec?.field ? row[spec.field] : undefined);
const hasContent = $derived(
	content !== null &&
		content !== undefined &&
		content !== "" &&
		(typeof content !== "object" || Object.keys(content).length > 0),
);

/** Label and amount of each figure, in reading order. */
let figures = $state<{ label: string; text: string }[]>([]);
let loading = $state(false);
let error = $state<string | null>(null);
let loadSeq = 0;
let printing = $state(false);

const payroll = $derived(spec?.kind === "payroll-totals");
const draft = $derived(payroll && row.status !== "POSTED");
const SLIP_COLUMNS = [
	{ name: "gross_minor", label: "Bruto" },
	{ name: "employee_bpjs_minor", label: "BPJS pegawai" },
	{ name: "pph21_minor", label: "PPh 21" },
	{ name: "net_minor", label: "Gaji bersih" },
];
const slipTable = $derived.by((): ReportTable | undefined => {
	if (!payroll || !printing) return undefined;
	const nameOf = (employee: unknown) =>
		relationLabel("mod_employees", employee) ??
		(relationPending("mod_employees", employee) ? "…" : "–");
	return {
		columns: [
			{ label: "Pegawai" },
			...SLIP_COLUMNS.map(({ label }) => ({ label, right: true })),
		],
		rows: slips
			.map((slip) => [
				nameOf(slip.employee_id),
				...SLIP_COLUMNS.map(({ name }) => rupiah(slip[name] ?? 0)),
			])
			.sort((a, b) => a[0].localeCompare(b[0], "id")),
		total: [
			"Jumlah",
			...SLIP_COLUMNS.map(({ name }) =>
				rupiah(slips.reduce((total, slip) => total + Number(slip[name] ?? 0), 0)),
			),
		],
	};
});
/** The record's own columns, so the sheet says what it is about. */
const recordFacts = $derived.by(() => {
	if (!view || payroll) return [];
	const fields = new Map(
		liveColumns(SCHEMA[view.table]?.columns as ColumnDef[] | undefined).map(
			(column) => [column.name, typedField(view, column)],
		),
	);
	// The depreciation figures already tell these two.
	const told = spec?.kind === "depreciation" ? ["purchase_minor", "useful_life_months"] : [spec?.field];
	return (view.columns ?? [])
		.filter((name) => !told.includes(name) && row[name] != null && row[name] !== "")
		.map((name) => ({
			label: fields.get(name)?.label ?? name,
			text: cellText(name, row[name], fields.get(name), row),
		}));
});

/** The payslips behind the totals, for the printed recap. */
let slips = $state<Row[]>([]);

async function payrollTotals() {
	const body = await session.client.apiList<{ data?: Row[] }>(
		`/payroll/runs/${encodeURIComponent(id)}/payslips`,
	);
	slips = body.data ?? [];
	const sum = (column: string) =>
		rupiah(slips.reduce((total, slip) => total + Number(slip[column] ?? 0), 0));
	return [
		{ label: "Slip gaji", text: String(slips.length) },
		{ label: "Bruto", text: sum("gross_minor") },
		{ label: "BPJS karyawan", text: sum("employee_bpjs_minor") },
		{ label: "PPh 21", text: sum("pph21_minor") },
		{ label: "Dibayarkan", text: sum("net_minor") },
	];
}

async function depreciation() {
	const body = await session.client.apiList<{ data?: Record<string, unknown> }>(
		`/assets/${encodeURIComponent(id)}/depreciation`,
	);
	const data = body.data ?? {};
	return [
		{ label: "Harga perolehan", text: rupiah(data.purchase_minor ?? row.purchase_minor ?? 0) },
		{ label: "Umur manfaat", text: `${Number(data.useful_life_months ?? row.useful_life_months ?? 0)} bulan` },
		{ label: "Penyusutan per bulan", text: rupiah(data.monthly_depreciation_minor ?? 0) },
		{ label: "Nilai buku kini", text: rupiah(data.book_value_minor ?? 0) },
	];
}

async function load() {
	const seq = ++loadSeq;
	figures = [];
	error = null;
	if (!id || !spec || spec.kind === "content") return;
	loading = true;
	try {
		const read = spec.kind === "depreciation" ? await depreciation() : await payrollTotals();
		if (seq === loadSeq) figures = read;
	} catch (e) {
		if (seq === loadSeq)
			error = e instanceof Error ? e.message : "Gagal memuat perhitungan.";
	} finally {
		if (seq === loadSeq) loading = false;
	}
}

$effect(() => {
	void row;
	void spec;
	void load();
});
</script>

{#if spec && (spec.kind !== "content" || hasContent)}
	<section class="space-y-3 rounded-xl border border-slate-200 bg-white p-5">
		<div class="flex flex-wrap items-start justify-between gap-2">
			<div>
				<h2 class="text-base font-semibold text-slate-900">{spec.title}</h2>
				<p class="text-xs text-slate-600">{spec.description}</p>
			</div>
			{#if spec.printable && !loading && !error && !(payroll && slips.length === 0)}
				<Button size="sm" variant="secondary" icon="printer" onclick={() => (printing = true)}>Cetak</Button>
			{/if}
		</div>

		{#if spec.kind === "content"}
			{#if typeof content === "string"}
				<div class="text-sm break-words whitespace-pre-wrap text-slate-800">{content}</div>
			{:else}
				<div class="text-sm text-slate-800">
					<ObjectView value={content} parts={view?.fields?.[spec.field ?? ""]?.parts} />
				</div>
			{/if}
		{:else if error}
			<Banner tone="warning">
				{error}
				<Button size="sm" onclick={() => void load()}>Coba lagi</Button>
			</Banner>
		{:else if loading}
			<p class="py-3 text-sm text-slate-600">Menghitung…</p>
		{:else}
			<dl class="grid grid-cols-2 gap-4 text-sm lg:grid-cols-5">
				{#each figures as figure (figure.label)}
					<div>
						<dt class="text-xs text-slate-600">{figure.label}</dt>
						<dd class="mt-0.5 font-semibold text-slate-900 tabular-nums">{figure.text}</dd>
					</div>
				{/each}
			</dl>
		{/if}
	</section>
{/if}

{#if printing && spec}
	<ReportDialog
		title={payroll ? `Rekap gaji${draft ? " (draf)" : ""}` : spec.title}
		subtitle={payroll
			? `Periode ${periodLabel(row.period)}`
			: view
				? titleOf(view.table, row, relationLabel)
				: ""}
		facts={payroll
			? [{ label: "Jumlah pegawai", text: String(slips.length) }]
			: [...recordFacts, ...figures]}
		table={slipTable}
		signers={payroll ? ["Pimpinan", "Bagian Keuangan"] : []}
		warning={draft ? "Periode ini belum diposting, jadi rekap tercetak dengan tanda \"Draf\"." : ""}
		onClose={() => (printing = false)}
	>
		{#if spec.kind === "content"}
			{#if typeof content === "string"}
				<div style="white-space:pre-wrap">{content}</div>
			{:else}
				<ObjectView value={content} parts={view?.fields?.[spec.field ?? ""]?.parts} />
			{/if}
		{/if}
	</ReportDialog>
{/if}
