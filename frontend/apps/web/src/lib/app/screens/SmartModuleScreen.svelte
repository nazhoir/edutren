<script lang="ts">
// Purpose-built screen for the 30 custom module views (board, summary, calendar, workspace).
// Reads real backend rows via `httpApiAdapter.listRows`, supports live search, filtering,
// CSV export, a printed report, and a working tab to the underlying `DynamicModuleView` CRUD form.
import { session } from "#lib";
import { homeCrumb } from "../shell/sessionNav";
import { autoDateId, enumLabel, rupiah } from "../../shared/core/format";
import { columnLabel as sharedColumnLabel } from "../../shared/core/labels";
import type { ColumnDef, Row } from "../../shared/core/index";
import { moduleByCode } from "../../modules/index";
import { SCHEMA } from "../../shared/schema/schema";
import { titleOf } from "../../shared/schema/titles";
import {
	Banner,
	Button,
	EmptyState,
	PageHeader,
	Progress,
	StatusBadge,
	Tabs,
	stackTable,
} from "../../shared/ui/index";
import { controlClass, searchClass } from "../../shared/ui/form/control";
import ReportDialog from "../../print/ReportDialog.svelte";
import { filterLine, type ReportTable } from "../../print/report";
import SemesterSelect from "../data/SemesterSelect.svelte";
import { inSemester, SEMESTER_RULES } from "../data/semester";
import { semesterChoice } from "../data/semesterChoice.svelte";
import { httpApiAdapter, staffReadEndpointForTable } from "../adapter";
import { cellText, rowMatches } from "../data/cellText";
import { fallbackView, isSummaryScreen } from "../customScreens";
import DynamicModuleView from "../data/DynamicModuleView.svelte";
import { liveColumns, type TypedField, typedField } from "../data/form";
import { viewAllowedInContext } from "../shell/liveNav";
import { DEEP_ROWS, everyPage } from "../shell/pages";
import { relationLabel } from "../data/relationLabels.svelte";
import { viewHref } from "../viewSlugs";
import { SMART_SCREEN_SPECS } from "./screenSpecs";

const HIDDEN_KEYS = new Set(["id", "scope_type", "scope_id"]);
const DAY_LABELS = [
	"Ahad",
	"Senin",
	"Selasa",
	"Rabu",
	"Kamis",
	"Jumat",
	"Sabtu",
];

const {
	code,
	viewKey,
}: {
	code: string;
	viewKey: string;
} = $props();

const mod = $derived(moduleByCode(code));
const category = $derived(session.activeContext?.institution_category ?? null);
const scopeType = $derived(session.activeContext?.scope_type ?? null);
const customView = $derived(mod?.views.find((v) => v.key === viewKey));
const twinView = $derived(
	customView
		? mod?.views.find(
				(v) =>
					!v.custom &&
					!v.hidden &&
					v.table === customView.table &&
					viewAllowedInContext(v, category, scopeType),
			)
		: undefined,
);
const effectiveView = $derived(
	customView ? fallbackView(customView, twinView) : undefined,
);
const spec = $derived(
	(customView?.custom && SMART_SCREEN_SPECS[customView.custom]) || {
		mode: "workspace" as const,
		title: customView?.label ?? "Layar modul",
		description: customView?.description ?? "",
		icon: customView?.icon ?? mod?.icon ?? "grid",
	},
);
const fieldOf = $derived(
	new Map<string, TypedField>(
		effectiveView
			? [spec.joined ?? "", effectiveView.table].flatMap((table) =>
					liveColumns(SCHEMA[table]?.columns as ColumnDef[] | undefined).map(
						(column): [string, TypedField] => [
							column.name,
							typedField(effectiveView, column),
						],
					),
				)
			: [],
	),
);
const summaryOnly = $derived(customView ? isSummaryScreen(customView) : false);
const readEndpoint = $derived(
	effectiveView
		? staffReadEndpointForTable(effectiveView.table, effectiveView.module)
		: null,
);

let activeTab = $state<"primary" | "manage">("primary");
let rows = $state<Row[]>([]);
let nextCursor = $state<string | null>(null);
let loading = $state(true);
let loadingMore = $state(false);
let error = $state<string | null>(null);
let query = $state("");
let statusFilter = $state("ALL");
let printing = $state(false);

const availableKeys = $derived.by(() => {
	const set = new Set<string>();
	for (const r of rows) {
		for (const k of Object.keys(r)) set.add(k);
	}
	return set;
});

const statusField = $derived.by(() => {
	if (spec.statusField && availableKeys.has(spec.statusField)) {
		return spec.statusField;
	}
	return availableKeys.has("status") ? "status" : undefined;
});

const dateField = $derived.by(() => {
	if (spec.dateField && availableKeys.has(spec.dateField))
		return spec.dateField;
	for (const candidate of [
		"starts_on",
		"starts_at",
		"recorded_on",
		"effective_date",
		"session_at",
		"submitted_at",
		"posted_at",
		"created_at",
	]) {
		if (availableKeys.has(candidate)) return candidate;
	}
	return undefined;
});

const groupField = $derived.by(() => {
	if (spec.groupField && availableKeys.has(spec.groupField)) {
		return spec.groupField;
	}
	return statusField;
});

const amountField = $derived(
	spec.amountField && availableKeys.has(spec.amountField)
		? spec.amountField
		: undefined,
);

/** A code in the words of the table shown. */
const said = (value: unknown, column: string | undefined = statusField) =>
	enumLabel(value, `${effectiveView?.table}.${column}`);
const statusOptions = $derived.by(() => {
	if (!statusField) return [];
	const seen = new Set<string>();
	for (const r of rows) {
		const val = r[statusField];
		if (val !== null && val !== undefined && String(val).trim() !== "") {
			seen.add(String(val));
		}
	}
	return [...seen].sort();
});

const bySemester = $derived(
	Boolean(effectiveView && effectiveView.table in SEMESTER_RULES),
);

const filtered = $derived.by(() => {
	const term = query.trim().toLowerCase();
	const semester = bySemester ? semesterChoice.selected : undefined;
	const table = effectiveView?.table ?? "";
	return rows.filter((r) => {
		if (semester && !inSemester(table, r, semester, semesterChoice.all))
			return false;
		if (
			statusFilter !== "ALL" &&
			statusField &&
			String(r[statusField] ?? "") !== statusFilter
		) {
			return false;
		}
		if (!term) return true;
		return rowMatches(r, term, fieldOf.values(), HIDDEN_KEYS);
	});
});

const displayCols = $derived.by(() => {
	const preferred = (spec.titleFields ?? []).filter((k) =>
		availableKeys.has(k),
	);
	const extras = [statusField, groupField, dateField, amountField].filter(
		(k): k is string => Boolean(k) && !preferred.includes(k as string),
	);
	const merged = [...new Set([...preferred, ...extras])];
	if (merged.length >= 2) return merged.slice(0, 6);
	const fallback = [...availableKeys]
		.filter(
			(k) =>
				k !== "id" &&
				k !== "scope_type" &&
				k !== "scope_id" &&
				k !== "created_by" &&
				k !== "updated_at",
		)
		.slice(0, 6);
	return merged.length
		? [...new Set([...merged, ...fallback])].slice(0, 6)
		: fallback;
});

const totalAmount = $derived(
	amountField
		? filtered.reduce((sum, r) => sum + (Number(r[amountField]) || 0), 0)
		: null,
);

const breakdown = $derived.by(() => {
	if (!groupField) return [];
	const counts = new Map<string, number>();
	for (const r of filtered) {
		const raw = r[groupField];
		const key =
			raw === null || raw === undefined || raw === ""
				? "Tidak diisi"
				: String(raw);
		counts.set(key, (counts.get(key) ?? 0) + 1);
	}
	return [...counts.entries()]
		.sort((a, b) => b[1] - a[1])
		.map(([value, count]) => ({
			// Two groups can share a label, e.g. outlets of the same name or names still loading.
			value,
			label:
				value === "Tidak diisi"
					? value
					: formatValue(groupField ?? "", {
							id: "",
							[groupField ?? ""]: value,
						}),
			count,
		}));
});

const boardGroups = $derived.by(() => {
	if (!statusField) {
		return [{ key: "ALL", label: "Semua data", items: filtered }];
	}
	const ordered = new Map<string, Row[]>();
	for (const c of spec.boardColumns ?? []) ordered.set(c, []);
	for (const r of filtered) {
		const key = String(r[statusField] ?? "LAINNYA");
		if (!ordered.has(key)) ordered.set(key, []);
		ordered.get(key)?.push(r);
	}
	return [...ordered.entries()]
		.filter(([, items], _, arr) => items.length > 0 || arr.length <= 6)
		.map(([key, items]) => ({
			key,
			label: said(key),
			items,
		}));
});

const calendarGroups = $derived.by(() => {
	const map = new Map<string, Row[]>();
	for (const r of filtered) {
		const raw = dateField ? r[dateField] : null;
		let key = "Tanpa tanggal";
		if (dateField === "day_of_week" && raw !== null && raw !== undefined) {
			const idx = Number(raw);
			key =
				Number.isInteger(idx) && idx >= 0 && idx <= 6
					? DAY_LABELS[idx]
					: String(raw);
		} else if (raw) {
			key = String(raw).slice(0, 10);
		}
		if (!map.has(key)) map.set(key, []);
		map.get(key)?.push(r);
	}
	return [...map.entries()].sort((a, b) => a[0].localeCompare(b[0]));
});

function formatCalendarDay(day: string): string {
	return /^\d{4}-\d{2}-\d{2}$/.test(day) ? autoDateId(day) : day;
}

function columnLabel(name: string): string {
	return fieldOf.get(name)?.label ?? sharedColumnLabel(name);
}

function formatValue(name: string, row: Row): string {
	return cellText(name, row[name], fieldOf.get(name), row);
}

function rowTitle(row: Row): string {
	if (effectiveView) {
		const t = titleOf(effectiveView.table, row, relationLabel);
		if (t && t !== "—") return t;
	}
	for (const k of spec.titleFields ?? []) {
		if (
			row[k] !== null &&
			row[k] !== undefined &&
			String(row[k]).trim() !== ""
		) {
			return formatValue(k, row);
		}
	}
	return String(row.id ?? "Data");
}

function rowDetailHref(row: Row): string | null {
	if (!twinView || row.id == null) return null;
	return `${viewHref(code, twinView.key)}/${encodeURIComponent(String(row.id))}`;
}

function csvCell(value: unknown): string {
	const raw = value === null || value === undefined ? "" : String(value);
	const safe = /^[=+\-@\t\r]/.test(raw) ? `'${raw}` : raw;
	return `"${safe.replace(/"/g, '""')}"`;
}

function exportCsv() {
	if (filtered.length === 0) return;
	const headers = displayCols.length ? displayCols : Object.keys(filtered[0]);
	const lines = [
		headers.map((h) => csvCell(columnLabel(h))).join(","),
		...filtered.map((r) =>
			headers
				.map((h) => csvCell(/_id$/.test(h) ? formatValue(h, r) : r[h]))
				.join(","),
		),
	];
	const url = URL.createObjectURL(
		new Blob([lines.join("\n")], { type: "text/csv;charset=utf-8" }),
	);
	const a = document.createElement("a");
	a.href = url;
	a.download = `${effectiveView?.table ?? viewKey}.csv`;
	a.click();
	setTimeout(() => URL.revokeObjectURL(url), 1000);
}

const printTable = $derived.by((): ReportTable | undefined => {
	if (!printing) return undefined;
	const items =
		spec.mode === "calendar"
			? calendarGroups.flatMap(([, day]) => day)
			: filtered;
	return {
		columns: displayCols.map((name) => ({
			label: columnLabel(name),
			right: name === amountField || /_minor$/.test(name),
		})),
		rows: items.map((row) => displayCols.map((name) => formatValue(name, row))),
		total:
			totalAmount === null
				? undefined
				: displayCols.map((name, index) =>
						name === amountField
							? rupiah(totalAmount)
							: index === 0
								? "Jumlah"
								: "",
					),
	};
});
const printFacts = $derived([
	{ label: "Jumlah data", text: `${filtered.length}` },
	...(spec.mode !== "calendar" && breakdown.length > 1 && breakdown.length <= 12
		? [
				{
					label: groupField ? columnLabel(groupField) : "Status",
					text: breakdown
						.map(({ label, count }) => `${label} (${count})`)
						.join(", "),
				},
			]
		: []),
]);
const printFilters = $derived(
	filterLine([
		{
			label: "Semester",
			value: bySemester ? semesterChoice.selected?.label : "",
		},
		{
			label: "Status",
			value: statusFilter === "ALL" ? "" : said(statusFilter),
		},
		{ label: "Pencarian", value: query },
	]),
);

let loadSeq = 0;

async function load(more = false) {
	const seq = ++loadSeq;
	if (!effectiveView || !readEndpoint) {
		loading = false;
		loadingMore = false;
		rows = [];
		nextCursor = null;
		return;
	}
	if (more) {
		if (!nextCursor || loadingMore) return;
		loadingMore = true;
	} else {
		loading = true;
		error = null;
	}
	try {
		const view = effectiveView;
		if (bySemester) await semesterChoice.load();
		// The totals above the list are only right when the whole list is read.
		const { items, next } = await everyPage(
			async (cursor) => {
				const res = await httpApiAdapter.listRows(view, { limit: 100, cursor });
				return { items: res.items, next: res.nextCursor };
			},
			DEEP_ROWS,
			more ? nextCursor : null,
		);
		if (seq !== loadSeq) return;
		rows = more ? [...rows, ...items] : items;
		nextCursor = next;
	} catch (e) {
		if (seq !== loadSeq) return;
		if (!more) rows = [];
		error = e instanceof Error ? e.message : "Gagal memuat data layar.";
	} finally {
		if (seq === loadSeq) {
			loading = false;
			loadingMore = false;
		}
	}
}

$effect(() => {
	void code;
	void viewKey;
	activeTab = "primary";
	statusFilter = "ALL";
	query = "";
	void load();
});

const modeLabel = $derived(
	spec.mode === "board"
		? "Papan status"
		: spec.mode === "summary"
			? "Ringkasan"
			: spec.mode === "calendar"
				? "Agenda"
				: "Ringkasan kerja",
);

const relatedLinks = $derived(
	(spec.related ?? []).filter((item) =>
		mod?.views.some((v) => v.key === item.key && !v.hidden),
	),
);
</script>

<svelte:head>
	<title>{spec.title} · {mod?.label ?? "Modul"} · Edutren</title>
</svelte:head>

<div class="space-y-4">
	<PageHeader
		title={spec.title}
		description={spec.description}
		icon={spec.icon}
		crumbs={[
					homeCrumb(),
					{ label: mod?.label ?? code, href: `/modules/${code}` },
					{ label: spec.title },
				]}
	>
		{#snippet actions()}
			<Button size="sm" variant="secondary" icon="refresh" onclick={() => void load()}>Muat ulang</Button>
			{#if filtered.length > 0}
				<Button size="sm" variant="secondary" icon="download" onclick={exportCsv}>Ekspor CSV</Button>
			{/if}
			{#if spec.printable && activeTab === "primary" && !loading && filtered.length > 0}
				<Button size="sm" variant="secondary" icon="printer" onclick={() => (printing = true)}>Cetak</Button>
			{/if}
			{#if bySemester}<SemesterSelect />{/if}
			{#each relatedLinks as link (link.key)}
				<Button size="sm" variant="ghost" href={viewHref(code, link.key)}>{link.label}</Button>
			{/each}
		{/snippet}
	</PageHeader>

	{#if !summaryOnly}
		<Tabs
			label="Mode tampilan"
			tabs={[
				{ key: "primary", label: modeLabel, count: filtered.length },
				{ key: "manage", label: "Tabel & formulir" },
			]}
			active={activeTab}
			onChange={(k) => (activeTab = k as typeof activeTab)}
		/>
	{/if}

	{#if activeTab === "manage" && !summaryOnly}
		<DynamicModuleView {code} {viewKey} skipCustom />
	{:else}
		{#if error}
			<Banner tone="danger" onDismiss={() => (error = null)}>{error}</Banner>
		{/if}

		<div class="grid gap-3 sm:grid-cols-3">
			<div class="rounded-lg border border-slate-200 bg-white p-3">
				<p class="text-xs text-slate-500">Data ditampilkan</p>
				<p class="text-2xl font-semibold text-slate-900 tabular-nums">{filtered.length}{nextCursor ? "+" : ""}</p>
			</div>
			<div class="rounded-lg border border-teal-200 bg-teal-50/60 p-3">
				<p class="text-xs text-teal-800">{totalAmount !== null ? "Total nominal" : "Kelompok / status"}</p>
				<p class="text-2xl font-semibold text-teal-950 tabular-nums">
					{totalAmount !== null ? rupiah(totalAmount) : breakdown.length}
				</p>
			</div>
			<div class="rounded-lg border border-slate-200 bg-white p-3">
				<p class="text-xs text-slate-500">Kelompok terbanyak</p>
				<p class="truncate text-lg font-semibold text-slate-900">
					{breakdown[0] ? `${breakdown[0].label} (${breakdown[0].count})` : "–"}
				</p>
			</div>
		</div>

		<div class="flex flex-wrap items-center gap-2">
			<div class="relative min-w-56 flex-1">
				<input
					type="search"
					class="{searchClass} pl-3"
					placeholder="Cari data pada layar ini…"
					aria-label="Cari data"
					bind:value={query}
				/>
			</div>
			{#if statusOptions.length > 0}
				<select class="{controlClass} w-auto min-w-44" aria-label="Filter status" bind:value={statusFilter}>
					<option value="ALL">Semua status</option>
					{#each statusOptions as opt (opt)}
						<option value={opt}>{said(opt)}</option>
					{/each}
				</select>
			{/if}
		</div>

		{#if loading}
			<p class="py-10 text-center text-sm text-slate-500">Memuat data {spec.title.toLowerCase()}…</p>
		{:else if !readEndpoint}
			<EmptyState
				icon="lock"
				title="Endpoint belum tersedia"
				description="Layar ini belum terhubung ke endpoint daftar di server."
			/>
		{:else if filtered.length === 0}
			<EmptyState
				icon={spec.icon}
				title={rows.length === 0 ? "Belum ada data" : "Tidak ada hasil yang cocok"}
				description={rows.length === 0
					? "Data yang tercatat pada ruang kerja ini akan tampil otomatis di sini."
					: "Ubah kata kunci pencarian atau pilih filter status lain."}
			>
				{#if rows.length === 0 && !summaryOnly}
					<Button variant="primary" size="sm" onclick={() => (activeTab = "manage")}>
						Buka tabel &amp; formulir
					</Button>
				{/if}
			</EmptyState>
		{:else if spec.mode === "board"}
			<div class="grid gap-3 md:grid-cols-2 xl:grid-cols-3">
				{#each boardGroups as col (col.key)}
					<section class="rounded-xl border border-slate-200 bg-slate-50/70 p-3">
						<div class="mb-2 flex items-center justify-between gap-2">
							<h2 class="text-xs font-semibold tracking-wide text-slate-700 uppercase">{col.label}</h2>
							<span class="rounded-full bg-white px-2 py-0.5 text-xs font-medium text-slate-600 tabular-nums">{col.items.length}</span>
						</div>
						{#if col.items.length === 0}
							<p class="rounded-lg border border-dashed border-slate-200 bg-white px-3 py-4 text-center text-xs text-slate-400">
								Kosong
							</p>
						{:else}
							<ul class="space-y-2">
								{#each col.items as item, idx (item.id ?? idx)}
									{@const href = rowDetailHref(item)}
									<li class="rounded-lg border border-slate-200 bg-white p-3">
										<div class="flex items-start justify-between gap-2">
											{#if href}
												<a {href} class="text-sm font-semibold text-slate-900 hover:text-teal-800 hover:underline">
													{rowTitle(item)}
												</a>
											{:else}
												<p class="text-sm font-semibold text-slate-900">{rowTitle(item)}</p>
											{/if}
											{#if statusField && item[statusField]}
												<StatusBadge value={item[statusField]} label={said(item[statusField])} />
											{/if}
										</div>
										<div class="mt-1.5 flex flex-wrap gap-x-3 gap-y-0.5 text-xs text-slate-500">
											{#each (spec.subtitleFields ?? []).filter((k) => item[k] != null && item[k] !== "") as k (k)}
												<span>{columnLabel(k)}: {formatValue(k, item)}</span>
											{/each}
											{#if dateField && item[dateField]}
												<span>{formatValue(dateField, item)}</span>
											{/if}
										</div>
									</li>
								{/each}
							</ul>
						{/if}
					</section>
				{/each}
			</div>
		{:else if spec.mode === "calendar"}
			<div class="space-y-3">
				{#each calendarGroups as [day, items] (day)}
					<section class="rounded-xl border border-slate-200 bg-white p-4">
						<div class="mb-2 flex items-center justify-between border-b border-slate-100 pb-2">
							<h2 class="text-sm font-semibold text-slate-900">
								{formatCalendarDay(day)}
							</h2>
							<span class="text-xs text-slate-500 tabular-nums">{items.length} entri</span>
						</div>
						<ul class="divide-y divide-slate-100">
							{#each items as item, idx (item.id ?? idx)}
								{@const href = rowDetailHref(item)}
								<li class="flex flex-wrap items-center justify-between gap-2 py-2.5 text-sm">
									<div class="min-w-0">
										{#if href}
											<a {href} class="font-medium text-slate-900 hover:text-teal-800 hover:underline">{rowTitle(item)}</a>
										{:else}
											<p class="font-medium text-slate-900">{rowTitle(item)}</p>
										{/if}
										<p class="text-xs text-slate-500">
											{displayCols.slice(0, 3).map((k) => `${columnLabel(k)}: ${formatValue(k, item)}`).join(" · ")}
										</p>
									</div>
									{#if statusField && item[statusField]}
										<StatusBadge value={item[statusField]} label={said(item[statusField])} />
									{/if}
								</li>
							{/each}
						</ul>
					</section>
				{/each}
			</div>
		{:else}
			{#if breakdown.length > 0 && breakdown.length <= 12}
				<section class="rounded-xl border border-slate-200 bg-white p-4">
					<h2 class="mb-3 text-sm font-semibold text-slate-900">
						Distribusi menurut {groupField ? columnLabel(groupField).toLowerCase() : "status"}
					</h2>
					<div class="grid gap-2.5 sm:grid-cols-2">
						{#each breakdown as entry (entry.value)}
							<Progress
								label={`${entry.label} (${entry.count})`}
								value={entry.count}
								max={Math.max(1, filtered.length)}
								showValue
							/>
						{/each}
					</div>
				</section>
			{/if}

			<div class="overflow-x-auto rounded-xl border border-slate-200 bg-white">
				<table {@attach stackTable} class="min-w-[600px] w-full divide-y divide-slate-200 text-left text-xs">
					<thead class="bg-slate-50 font-semibold text-slate-600 uppercase">
						<tr>
							{#each displayCols as col (col)}
								<th scope="col" class="px-3 py-2.5">{columnLabel(col)}</th>
							{/each}
							{#if twinView}
								<th scope="col" class="px-3 py-2.5 text-right">Detail</th>
							{/if}
						</tr>
					</thead>
					<tbody class="divide-y divide-slate-100">
						{#each filtered as item, idx (item.id ?? idx)}
							{@const href = rowDetailHref(item)}
							<tr class="hover:bg-slate-50/70">
								{#each displayCols as col (col)}
									<td class="px-3 py-2.5 text-slate-800">
										{#if col === statusField && item[col]}
											<StatusBadge value={item[col]} label={said(item[col], col)} />
										{:else}
											{formatValue(col, item)}
										{/if}
									</td>
								{/each}
								{#if twinView}
									<td class="px-3 py-2.5 text-right">
										{#if href}
											<a {href} class="-my-2 inline-flex min-h-10 items-center px-1 font-medium text-teal-800 hover:underline">Buka</a>
										{/if}
									</td>
								{/if}
							</tr>
						{/each}
					</tbody>
				</table>
			</div>
		{/if}
		{#if !loading && nextCursor && readEndpoint}
			<div class="flex justify-center pt-1">
				<Button size="sm" variant="secondary" loading={loadingMore} onclick={() => void load(true)}>
					Muat lebih banyak
				</Button>
			</div>
		{/if}
	{/if}
</div>

{#if printing}
	<ReportDialog
		title={spec.title}
		subtitle={printFilters}
		facts={printFacts}
		table={printTable}
		warning={nextCursor
			? `Baru ${filtered.length} data yang termuat. Tekan Muat lebih banyak di bawah daftar bila semuanya perlu dicetak.`
			: ""}
		onClose={() => (printing = false)}
	/>
{/if}
