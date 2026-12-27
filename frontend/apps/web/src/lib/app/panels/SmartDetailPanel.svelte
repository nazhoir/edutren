<script lang="ts">
// Shared detail panel; `panelSpecs.ts` says what each one shows.
import { session } from "#lib";
import { rupiah } from "../../shared/core/format";
import type { Row } from "../../shared/core/index";
import { moduleByCode } from "../../modules/index";
import { Banner, Button } from "../../shared/ui/index";
import ObjectView from "../data/ObjectView.svelte";
import { everyPage } from "../shell/pages";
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

/** Payslips read for the totals; a run has one per employee. */
const MAX_PAYSLIPS = 2000;

async function payrollTotals() {
	const { items } = await everyPage<Row>(async (cursor) => {
		const body = await session.client.apiList<{
			data?: Row[];
			meta?: { next_cursor?: string | null };
		}>("/payroll/payslips", `limit=100${cursor ? `&cursor=${cursor}` : ""}`);
		return { items: body.data ?? [], next: body.meta?.next_cursor };
	}, MAX_PAYSLIPS);
	const slips = items.filter((slip) => slip.run_id === id);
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
			{#if spec.printable}
				<Button size="sm" variant="secondary" icon="printer" onclick={() => window.print()}>Cetak</Button>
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
