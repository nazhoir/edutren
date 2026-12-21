<script lang="ts">
import { onDestroy } from "svelte";
import { searchClass } from "../shared/ui/form/control";
// Entity picker for the real UI: searches through the API (not the demo memory index).
// The stored value is the row id; the label is read from the target table's endpoint.

import { session } from "#lib";
import type { Row } from "../shared/core/index";
import { enumLabel, maskNik } from "../shared/core/index";
import { moduleByCode } from "../shared/modules/index";
import { Icon } from "../shared/ui/index";
import { readEndpointForTable, referenceEndpointForTable } from "./adapter";
import { tableModule } from "./capabilities";

interface Props {
	id: string;
	/** Target table (e.g. mod_students). */
	table: string;
	value: unknown;
	onChange: (value: string | null) => void;
	label?: string;
	placeholder?: string;
	disabled?: boolean;
	invalid?: boolean;
	describedBy?: string;
}

const {
	id,
	table,
	value,
	onChange,
	label,
	placeholder = "Ketik untuk mencari…",
	disabled = false,
	invalid = false,
	describedBy,
}: Props = $props();

const PAGE = 25;
const isPerson = $derived(
	["mod_students", "mod_employees", "core_persons", "mod_applicants"].includes(
		table,
	),
);
// The target table belongs to a module that is not installed: do not search (it would be a 403), give
// a note so the user knows which module must be installed first.
const ownerModule = $derived(tableModule(table));
const ownerMissing = $derived(
	Boolean(
		ownerModule && !session.enabledModules.includes(ownerModule as string),
	),
);
const ownerLabel = $derived(
	ownerModule ? (moduleByCode(ownerModule)?.label ?? ownerModule) : "",
);

let query = $state("");
let open = $state(false);
let loading = $state(false);
let error = $state<string | null>(null);
let rows = $state<Row[]>([]);
let selected = $state<Row | null>(null);
let highlighted = $state(0);
let timer: ReturnType<typeof setTimeout> | undefined;
let blurTimer: ReturnType<typeof setTimeout> | undefined;
let searchSeq = 0;
let selectedSeq = 0;

onDestroy(() => {
	clearTimeout(timer);
	clearTimeout(blurTimer);
});

/** Row title from the available identity columns. */
export function rowTitle(row: Row): string {
	for (const key of [
		"full_name",
		"name",
		"title",
		"label",
		"holder_name",
		"subject",
		"code",
		"barcode",
		"invoice_number",
		"journal_number",
		"registration_number",
	]) {
		const val = row[key];
		if (val !== null && val !== undefined && String(val).trim() !== "") {
			return String(val);
		}
	}
	return `#${String(row.id).slice(0, 8)}`;
}

function sub(row: Row): string {
	const parts: string[] = [];
	if (row.nis) parts.push(`NIS ${String(row.nis)}`);
	if (row.nisn) parts.push(`NISN ${String(row.nisn)}`);
	if (row.nik) parts.push(`NIK ${maskNik(row.nik)}`);
	if (row.code && !row.nik) parts.push(String(row.code));
	// The status is stored as an enum code (`PLANNED`); show its Indonesian label.
	if (row.status) parts.push(enumLabel(row.status));
	return parts.join(" · ");
}

async function load(term: string) {
	const seq = ++searchSeq;
	loading = true;
	error = null;
	try {
		if (ownerMissing) {
			if (seq !== searchSeq) return;
			rows = [];
			error = `Modul ${ownerLabel} belum aktif, jadi pilihan ini belum bisa dimuat.`;
			return;
		}
		// A table (`mod_students`) is not an API path; map it to the lightweight reference list
		// (id + label, all roles) or the full list when that table is not referenced.
		const base =
			referenceEndpointForTable(table) ?? readEndpointForTable(table);
		if (!base) {
			if (seq !== searchSeq) return;
			rows = [];
			error = `Pilihan untuk tabel ${table} belum punya endpoint.`;
			return;
		}
		const qs = new URLSearchParams({ limit: String(PAGE) });
		if (term.trim()) qs.set("q", term.trim());
		const body = await session.client.apiList<{
			data?: Row[] | { items?: Row[] };
		}>(base, qs.toString());
		if (seq !== searchSeq) return;
		const list = Array.isArray(body.data)
			? body.data
			: (body.data?.items ?? []);
		rows = list.filter((row) => row.archived_at == null);
		highlighted = 0;
	} catch (e) {
		if (seq !== searchSeq) return;
		rows = [];
		const status =
			"status" in Object(e ?? {})
				? Number((e as { status?: number }).status)
				: 0;
		error =
			status === 403
				? "Anda tidak berhak membaca data pilihan ini."
				: e instanceof Error
					? e.message
					: "Gagal memuat pilihan.";
	} finally {
		if (seq === searchSeq) loading = false;
	}
}

// Load when the box opens; typing is debounced by 250 ms.
$effect(() => {
	void table;
	if (!open) return;
	clearTimeout(timer);
	timer = setTimeout(() => void load(query), 250);
	return () => clearTimeout(timer);
});

// Fetch the label of the selected row even when it is not in the search results.
$effect(() => {
	const current = value ? String(value) : "";
	if (!current) {
		selected = null;
		return;
	}
	if (selected?.id === current) return;
	if (ownerMissing) return;
	const seq = ++selectedSeq;
	void (async () => {
		const base =
			referenceEndpointForTable(table) ?? readEndpointForTable(table);
		if (!base) return;
		try {
			const body = await session.client.apiGet<{ data?: Row }>(base, current);
			if (seq !== selectedSeq) return;
			selected = body.data ?? null;
		} catch {
			// label optional; the value is still stored
		}
	})();
});

function choose(row: Row | null) {
	clearTimeout(blurTimer);
	selected = row;
	onChange(row ? String(row.id) : null);
	query = "";
	open = false;
}

function onKey(event: KeyboardEvent) {
	if (event.key === "ArrowDown") {
		event.preventDefault();
		open = true;
		highlighted = Math.min(rows.length - 1, highlighted + 1);
	} else if (event.key === "ArrowUp") {
		event.preventDefault();
		highlighted = Math.max(0, highlighted - 1);
	} else if (event.key === "Enter" && open) {
		event.preventDefault();
		const row = rows[highlighted];
		if (row) choose(row);
	} else if (event.key === "Escape") {
		open = false;
	}
}
</script>

<div class="relative">
	{#if selected && !open}
		<div
			class="flex min-h-11 items-center gap-2 rounded-md border bg-white px-3 py-1.5 {invalid
				? 'border-rose-400'
				: 'border-slate-300'} {disabled ? 'bg-slate-50' : ''}"
		>
			<Icon name={isPerson ? "user" : "link"} size={16} class="text-slate-500" />
			<div class="min-w-0 flex-1">
				<p class="truncate text-sm font-medium text-slate-900">{rowTitle(selected)}</p>
				{#if sub(selected)}
					<p class="truncate text-xs text-slate-500">{sub(selected)}</p>
				{/if}
			</div>
			{#if !disabled}
				<button
					type="button"
					class="cursor-pointer rounded px-2 py-1 text-xs font-medium text-teal-800 hover:bg-teal-50"
					onclick={() => (open = true)}
				>
					Ganti
				</button>
				<button
					type="button"
					class="grid size-8 cursor-pointer place-items-center rounded text-slate-500 hover:bg-slate-100"
					aria-label="Kosongkan pilihan"
					onclick={() => choose(null)}
				>
					<Icon name="x" size={15} />
				</button>
			{/if}
		</div>
	{:else}
		<div class="relative">
			<Icon
				name="search"
				size={16}
				class="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-slate-400"
			/>
			<input
				{id}
				type="text"
				role="combobox"
				aria-expanded={open}
				aria-controls="{id}-list"
				aria-autocomplete="list"
				aria-label={label}
				aria-invalid={invalid ? "true" : undefined}
				aria-describedby={describedBy}
				autocomplete="off"
				{disabled}
			 class={searchClass}
				placeholder={isPerson ? "Cari nama, NIK, atau NIS…" : placeholder}
				bind:value={query}
				onfocus={() => {
					clearTimeout(blurTimer);
					open = true;
				}}
				oninput={() => {
					open = true;
					highlighted = 0;
				}}
				onkeydown={onKey}
				onblur={() => {
					clearTimeout(blurTimer);
					blurTimer = setTimeout(() => (open = false), 150);
				}}
			/>
		</div>
	{/if}

	{#if open && !disabled}
		<ul
			id="{id}-list"
			role="listbox"
			class="absolute z-30 mt-1 max-h-72 w-full overflow-auto rounded-md border border-slate-200 bg-white py-1 shadow-lg"
		>
			{#each rows as row, index (row.id)}
				<li role="option" aria-selected={index === highlighted} tabindex="-1">
					<button
						type="button"
						class="flex w-full cursor-pointer flex-col items-start px-3 py-2 text-left text-sm {index ===
						highlighted
							? 'bg-teal-50'
							: 'hover:bg-slate-50'}"
						onmousedown={(e) => e.preventDefault()}
						onclick={() => choose(row)}
					>
						<span class="font-medium text-slate-900">{rowTitle(row)}</span>
						{#if sub(row)}<span class="text-xs text-slate-500">{sub(row)}</span>{/if}
					</button>
				</li>
			{:else}
				<li class="px-3 py-3 text-sm text-slate-600">
					{#if loading}
						Memuat pilihan…
					{:else if error}
						{error}
					{:else}
						Tidak ada yang cocok dengan "{query}".
					{/if}
				</li>
			{/each}
		</ul>
	{/if}
</div>
