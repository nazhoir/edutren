<script lang="ts">
// Shared detail panel for the 16 remaining `detailPanel` entries in `customScreens.ts`.
import { session } from "#lib";
import { autoDateId, rupiah } from "../../shared/core/format";
import type { Row } from "../../shared/core/index";
import { moduleByCode } from "../../shared/modules/index";
import { Banner, Button, StatusBadge } from "../../shared/ui/index";
import { SMART_PANEL_SPECS } from "./panelSpecs";

const {
	code,
	viewKey,
	row,
}: {
	code: string;
	viewKey: string;
	row: Row;
} = $props();

const view = $derived(moduleByCode(code)?.views.find((v) => v.key === viewKey));
const spec = $derived(
	(view?.detailPanel && SMART_PANEL_SPECS[view.detailPanel]) || {
		title: "Ringkasan lanjutan",
		description: "",
		kind: "summary-card" as const,
	},
);
const id = $derived(String(row.id ?? ""));

let items = $state<Row[]>([]);
let depreciation = $state<Record<string, unknown> | null>(null);
let loading = $state(false);
let error = $state<string | null>(null);
let loadSeq = 0;

function formatField(val: unknown, opts?: { money?: boolean; date?: boolean }): string {
	if (val === null || val === undefined || val === "") return "–";
	if (opts?.money) return rupiah(val);
	if (opts?.date) return autoDateId(val);
	if (typeof val === "object") return JSON.stringify(val);
	return String(val);
}

const payrollTotals = $derived.by(() => {
	if (view?.detailPanel !== "payroll/run-summary" || items.length === 0) return null;
	return items.reduce(
		(acc, r) => ({
			gross: acc.gross + Number(r.gross_minor ?? 0),
			bpjs: acc.bpjs + Number(r.employee_bpjs_minor ?? 0),
			pph21: acc.pph21 + Number(r.pph21_minor ?? 0),
			net: acc.net + Number(r.net_minor ?? 0),
		}),
		{ gross: 0, bpjs: 0, pph21: 0, net: 0 },
	);
});

const journalLines = $derived.by(() => {
	const raw = spec.jsonField ? row[spec.jsonField] : row.lines;
	return Array.isArray(raw) ? (raw as Array<Record<string, unknown>>) : [];
});

const journalTotals = $derived.by(() =>
	journalLines.reduce<{ debit: number; credit: number }>(
		(acc, l) => ({
			debit: acc.debit + Number(l.debit_minor ?? 0),
			credit: acc.credit + Number(l.credit_minor ?? 0),
		}),
		{ debit: 0, credit: 0 },
	),
);

const listCols = $derived.by(() => {
	if (items.length === 0) return [];
	return Object.keys(items[0])
		.filter((k) => k !== "scope_type" && k !== "scope_id" && k !== "id")
		.slice(0, 6);
});

async function load() {
	if (!id) return;
	const seq = ++loadSeq;
	if (spec.kind === "fetch-list" && spec.fetchPath) {
		loading = true;
		error = null;
		try {
			const url = spec.fetchPath.replace("{id}", encodeURIComponent(id));
			const res = await session.client.apiList<{
				data?: Row[] | { items?: Row[] };
			}>(url, "limit=100");
			if (seq !== loadSeq) return;
			const raw = res?.data;
			const all = Array.isArray(raw) ? raw : Array.isArray(raw?.items) ? raw.items : [];
			items = spec.fetchFilterKey
				? all.filter((r) => String(r[spec.fetchFilterKey as string] ?? "") === id)
				: all;
		} catch (e) {
			if (seq !== loadSeq) return;
			items = [];
			error = e instanceof Error ? e.message : "Gagal memuat data terkait.";
		} finally {
			if (seq === loadSeq) loading = false;
		}
	} else if (spec.kind === "depreciation") {
		loading = true;
		error = null;
		try {
			const res = await session.client.apiList<{ data?: Record<string, unknown> }>(
				`/assets/${encodeURIComponent(id)}/depreciation`,
			);
			if (seq !== loadSeq) return;
			depreciation = res?.data ?? null;
		} catch (e) {
			if (seq !== loadSeq) return;
			depreciation = null;
			error = e instanceof Error ? e.message : "Gagal memuat perhitungan penyusutan.";
		} finally {
			if (seq === loadSeq) loading = false;
		}
	} else {
		items = [];
		depreciation = null;
		loading = false;
		error = null;
	}
}

$effect(() => {
	void id;
	void spec.kind;
	void load();
});
</script>

<section class="space-y-3 rounded-xl border border-slate-200 bg-white p-4">
	<div class="flex flex-wrap items-center justify-between gap-2">
		<div>
			<h2 class="text-base font-semibold text-slate-900">{spec.title}</h2>
			{#if spec.description}
				<p class="text-xs text-slate-600">{spec.description}</p>
			{/if}
		</div>
		<div class="flex items-center gap-2">
			{#if row.status}
				<StatusBadge value={String(row.status)} />
			{/if}
			{#if spec.kind === "fetch-list" || spec.kind === "depreciation"}
				<Button size="sm" variant="secondary" icon="refresh" onclick={() => void load()}>Muat ulang</Button>
			{/if}
			{#if spec.printable}
				<Button size="sm" variant="secondary" icon="printer" onclick={() => window.print()}>Cetak</Button>
			{/if}
		</div>
	</div>

	{#if error}
		<Banner tone="warning" onDismiss={() => (error = null)}>{error}</Banner>
	{/if}

	{#if spec.highlightFields && spec.highlightFields.length > 0}
		<dl class="grid gap-2.5 rounded-lg bg-slate-50 p-3 text-xs sm:grid-cols-2 lg:grid-cols-3">
			{#each spec.highlightFields as f (f.key)}
				<div>
					<dt class="text-slate-500">{f.label}</dt>
					<dd class="font-medium text-slate-900">{formatField(row[f.key], f)}</dd>
				</div>
			{/each}
		</dl>
	{/if}

	{#if loading}
		<p class="py-3 text-xs text-slate-500">Memuat rincian…</p>
	{:else if spec.kind === "depreciation"}
		{@const purchase = Number(depreciation?.purchase_minor ?? row.purchase_minor ?? 0)}
		{@const life = Number(depreciation?.useful_life_months ?? row.useful_life_months ?? 0)}
		{@const monthly = Number(depreciation?.monthly_depreciation_minor ?? (life > 0 ? Math.floor(purchase / life) : 0))}
		{@const book = Number(depreciation?.book_value_minor ?? purchase)}
		<dl class="grid gap-3 rounded-lg bg-slate-50 p-4 text-sm sm:grid-cols-4">
			<div><dt class="text-xs text-slate-500">Harga perolehan</dt><dd class="font-semibold text-slate-900 tabular-nums">{rupiah(purchase)}</dd></div>
			<div><dt class="text-xs text-slate-500">Umur manfaat</dt><dd class="font-semibold text-slate-900">{life} bulan</dd></div>
			<div><dt class="text-xs text-slate-500">Penyusutan / bulan</dt><dd class="font-semibold text-amber-800 tabular-nums">{rupiah(monthly)}</dd></div>
			<div><dt class="text-xs text-slate-500">Nilai buku kini</dt><dd class="font-bold text-teal-900 tabular-nums">{rupiah(book)}</dd></div>
		</dl>
	{:else if spec.kind === "journal-lines"}
		{#if journalLines.length === 0}
			<p class="text-xs text-slate-500">Baris ayat jurnal tidak tersedia pada respons ringkasan ini.</p>
		{:else}
			<div class="overflow-x-auto rounded-lg border border-slate-200">
				<table class="w-full min-w-[420px] text-left text-xs">
					<thead class="bg-slate-50 text-slate-600">
						<tr>
							<th class="px-3 py-2">Akun / Keterangan</th>
							<th class="px-3 py-2 text-right">Debit</th>
							<th class="px-3 py-2 text-right">Kredit</th>
						</tr>
					</thead>
					<tbody class="divide-y divide-slate-100">
						{#each journalLines as line, i (i)}
							<tr>
								<td class="px-3 py-2 text-slate-800">{String(line.account_code ?? line.account_id ?? line.description ?? "–")}</td>
								<td class="px-3 py-2 text-right tabular-nums">{rupiah(line.debit_minor ?? 0)}</td>
								<td class="px-3 py-2 text-right tabular-nums">{rupiah(line.credit_minor ?? 0)}</td>
							</tr>
						{/each}
					</tbody>
					<tfoot class="bg-slate-50 font-semibold text-slate-900">
						<tr>
							<td class="px-3 py-2">Total {journalTotals.debit === journalTotals.credit ? "(Seimbang)" : "(Tidak seimbang)"}</td>
							<td class="px-3 py-2 text-right tabular-nums">{rupiah(journalTotals.debit)}</td>
							<td class="px-3 py-2 text-right tabular-nums">{rupiah(journalTotals.credit)}</td>
						</tr>
					</tfoot>
				</table>
			</div>
		{/if}
	{:else if spec.kind === "json-preview"}
		{@const raw = spec.jsonField ? row[spec.jsonField] : row}
		{#if raw === null || raw === undefined || raw === ""}
			<p class="text-xs text-slate-500">Belum ada konten tambahan tersimpan.</p>
		{:else if typeof raw === "string"}
			<div class="whitespace-pre-wrap rounded-lg border border-slate-200 bg-slate-50 p-3 text-xs text-slate-800">{raw}</div>
		{:else}
			<pre class="max-h-96 overflow-auto rounded-lg border border-slate-200 bg-slate-50 p-3 font-mono text-[11px] text-slate-800">{JSON.stringify(raw, null, 2)}</pre>
		{/if}
	{:else if spec.kind === "fetch-list"}
		{#if payrollTotals}
			<dl class="grid gap-3 rounded-lg bg-teal-50/60 p-3 text-xs sm:grid-cols-4">
				<div><dt class="text-teal-800">Total bruto</dt><dd class="font-semibold text-teal-950 tabular-nums">{rupiah(payrollTotals.gross)}</dd></div>
				<div><dt class="text-teal-800">BPJS karyawan</dt><dd class="font-semibold text-teal-950 tabular-nums">{rupiah(payrollTotals.bpjs)}</dd></div>
				<div><dt class="text-teal-800">PPh 21</dt><dd class="font-semibold text-teal-950 tabular-nums">{rupiah(payrollTotals.pph21)}</dd></div>
				<div><dt class="text-teal-800">Total THP</dt><dd class="text-sm font-bold text-teal-950 tabular-nums">{rupiah(payrollTotals.net)}</dd></div>
			</dl>
		{/if}
		{#if items.length === 0}
			<p class="text-xs text-slate-500">Belum ada data terkait yang tercatat.</p>
		{:else}
			<div class="overflow-x-auto rounded-lg border border-slate-200">
				<table class="w-full min-w-[480px] text-left text-xs">
					<thead class="bg-slate-50 text-slate-600">
						<tr>
							{#each listCols as col (col)}
								<th class="px-3 py-2 font-medium">{col.replace(/_/g, " ")}</th>
							{/each}
						</tr>
					</thead>
					<tbody class="divide-y divide-slate-100">
						{#each items as item, idx (item.id ?? idx)}
							<tr>
								{#each listCols as col (col)}
									<td class="px-3 py-2 text-slate-800">
										{formatField(item[col], { money: col.endsWith("_minor") })}
									</td>
								{/each}
							</tr>
						{/each}
					</tbody>
				</table>
			</div>
		{/if}
	{/if}
</section>
