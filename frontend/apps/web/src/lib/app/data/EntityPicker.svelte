<script lang="ts">
import { onDestroy, tick, untrack } from "svelte";
import { searchClass } from "../../shared/ui/form/control";
// Entity picker for the real UI: searches through the API (not the demo memory index).
// The stored value is the row id; the label is read from the target table's endpoint.

import { session } from "#lib";
import type { Row } from "../../shared/core/index";
import { enumLabel, maskNik, rupiah } from "../../shared/core/index";
import { moduleByCode } from "../../modules/index";
import { titleOf } from "../../shared/schema/titles";
import { Icon } from "../../shared/ui/index";
import {
	referenceEndpointForTable,
	staffReadEndpointForTable,
} from "../adapter";
import { tableModule } from "../capabilities";
import { DEEP_ROWS, everyPage } from "../shell/pages";
import { today } from "../actionFields";
import { roleByCode } from "../../shared/core/permissions";
import { relationLabel } from "./relationLabels.svelte";
import { currentSemester } from "./semester";
import { semesterChoice } from "./semesterChoice.svelte";

interface Props {
	id: string;
	/** Target table (e.g. mod_students). */
	table: string;
	/** List to pick from when it is narrower than the whole table. */
	endpoint?: string;
	/** Id that may not be picked. */
	exclude?: string | null;
	value: unknown;
	onChange: (value: string | null, auto?: boolean) => void;
	/** The whole row that was picked, for screens that use more than its id. */
	onPick?: (row: Row | null) => void;
	label?: string;
	placeholder?: string;
	/** Said when `endpoint` offers nothing. With it, a single choice is picked by itself. */
	emptyText?: string;
	/**
	 * A new record needs this: take the semester that is running, or the only row there is.
	 * Told apart from a choice of the user by the second argument of `onChange`.
	 */
	autoPick?: boolean;
	disabled?: boolean;
	invalid?: boolean;
	describedBy?: string;
}

const {
	id,
	table,
	endpoint,
	exclude = null,
	value,
	onChange,
	onPick,
	label,
	placeholder,
	emptyText,
	autoPick = false,
	disabled = false,
	invalid = false,
	describedBy,
}: Props = $props();

const PAGE = 25;
const isPerson = $derived(
	[
		"mod_students",
		"mod_employees",
		"student_persons",
		"employee_persons",
		"mandate_guardians",
		"core_persons",
		"mod_applicants",
	].includes(table),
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

/** `/refs` rows carry their own label; other rows are named the way the lists name them. */
function name(row: Row): string {
	if (typeof row.label === "string" && row.label) return row.label;
	if (typeof row.person_name === "string" && row.person_name)
		return row.person_name;
	return titleOf(table, row, relationLabel);
}

function sub(row: Row): string {
	const parts: string[] = [];
	if (row.nis) parts.push(`NIS ${String(row.nis)}`);
	if (row.nisn) parts.push(`NISN ${String(row.nisn)}`);
	if (row.nik) parts.push(`NIK ${maskNik(row.nik)}`);
	if (row.code && !row.nik) parts.push(String(row.code));
	// `/refs` rows carry one short hint (number, code, or semester) instead of columns.
	if (row.hint)
		parts.push(
			table === "core_users"
				? roleByCode(String(row.hint)).label
				: String(row.hint),
		);
	if (typeof row.balance_minor === "number")
		parts.push(`Saldo ${rupiah(row.balance_minor)}`);
	// The status is stored as an enum code (`PLANNED`); show its Indonesian label.
	if (row.status) parts.push(enumLabel(row.status));
	return parts.join(" · ");
}

async function readPage(base: string, params: Record<string, string>) {
	const body = await session.client.apiList<{
		data?: Row[] | { items?: Row[] };
		meta?: { next_cursor?: string | null };
	}>(base, new URLSearchParams(params).toString());
	return {
		items: Array.isArray(body.data) ? body.data : (body.data?.items ?? []),
		next: body.meta?.next_cursor,
	};
}

const searchesOnServer = $derived(
	!endpoint && Boolean(referenceEndpointForTable(table)),
);
let everything: { base: string; rows: Promise<Row[]> } | null = null;
/** Lists outside `/refs` mostly do not search on the server, so they are read once and searched here. */
function readAll(base: string): Promise<Row[]> {
	if (everything?.base !== base) {
		const rows = everyPage<Row>(
			(cursor) =>
				readPage(base, { limit: "100", ...(cursor ? { cursor } : {}) }),
			DEEP_ROWS,
		).then((result) => result.items);
		everything = { base, rows };
		rows.catch(() => (everything = null));
	}
	return everything.rows;
}

const shown = $derived.by(() => {
	const term = query.trim().toLowerCase();
	if (searchesOnServer || !term) return rows.slice(0, PAGE);
	return rows
		.filter((row) => `${name(row)} ${sub(row)}`.toLowerCase().includes(term))
		.slice(0, PAGE);
});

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
			endpoint ??
			referenceEndpointForTable(table) ??
			staffReadEndpointForTable(table);
		if (!base) {
			if (seq !== searchSeq) return;
			rows = [];
			error = `Pilihan untuk tabel ${table} belum punya endpoint.`;
			return;
		}
		const list = searchesOnServer
			? await readPage(base, {
					limit: String(PAGE),
					...(term.trim() ? { q: term.trim() } : {}),
				}).then((page) => page.items)
			: await readAll(base);
		if (seq !== searchSeq) return;
		rows = list.filter(
			(row) => row.archived_at == null && String(row.id) !== exclude,
		);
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

// A short list of its own is read at once: a single choice is made, and an empty list says why.
let offered = $state<number | null>(null);
$effect(() => {
	const base = endpoint;
	offered = null;
	if (!base || !emptyText) return;
	let stale = false;
	void readAll(base)
		.then((all) => {
			if (stale) return;
			offered = all.length;
			if (all.length === 1 && !untrack(() => value)) choose(all[0], true);
		})
		.catch(() => undefined);
	return () => {
		stale = true;
	};
});

/** The row nobody has to choose: the running semester, or the only one in the list. */
async function obvious(base: string): Promise<Row | undefined> {
	if (table === "edu_academic_periods") {
		await semesterChoice.load();
		const running = currentSemester(semesterChoice.all, today());
		return running && { ...running };
	}
	const list = (await readPage(base, { limit: "2" })).items;
	return list.length === 1 && list[0]?.archived_at == null
		? list[0]
		: undefined;
}

$effect(() => {
	const base = referenceEndpointForTable(table);
	if (!autoPick || endpoint || disabled || isPerson || ownerMissing || !base)
		return;
	if (untrack(() => value)) return;
	let stale = false;
	void obvious(base)
		.then((row) => {
			if (!stale && row && !untrack(() => value || open)) choose(row, true);
		})
		.catch(() => undefined);
	return () => {
		stale = true;
	};
});

// Load when the box opens; typing is debounced by 250 ms.
$effect(() => {
	void table;
	if (!open) {
		// Read again next time; a balance or a status may have changed.
		everything = null;
		return;
	}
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
			referenceEndpointForTable(table) ?? staffReadEndpointForTable(table);
		if (!base) return;
		let row = await session.client
			.apiGet<{ data?: Row }>(base, current)
			.then((body) => body.data)
			.catch(() => undefined);
		if (!row) {
			// Not every list has a page per row; the row is then found in the list itself.
			row = await readAll(base)
				.then((all) => all.find((item) => String(item.id) === current))
				.catch(() => undefined);
		}
		if (seq !== selectedSeq) return;
		// Without a name the value is still there, so never show it as an empty search box.
		selected = row ?? {
			id: current,
			label: "Sudah dipilih (nama tidak dapat dimuat)",
		};
	})();
});

/** Swaps the chosen value for the search box and moves the cursor there. */
async function change() {
	open = true;
	await tick();
	document.getElementById(id)?.focus();
}

function choose(row: Row | null, auto = false) {
	clearTimeout(blurTimer);
	selected = row;
	onChange(row ? String(row.id) : null, auto);
	onPick?.(row);
	query = "";
	open = false;
}

function showHighlighted() {
	void tick().then(() =>
		document
			.getElementById(`${id}-option-${highlighted}`)
			?.scrollIntoView({ block: "nearest" }),
	);
}

/** In a dialog the list can open below the visible part; it grows while the choices load. */
function intoView(list: HTMLElement) {
	const observer = new ResizeObserver(() =>
		list.scrollIntoView({ block: "nearest" }),
	);
	observer.observe(list);
	return () => observer.disconnect();
}

function onKey(event: KeyboardEvent) {
	if (event.key === "ArrowDown") {
		event.preventDefault();
		open = true;
		highlighted = Math.min(shown.length - 1, highlighted + 1);
		showHighlighted();
	} else if (event.key === "ArrowUp") {
		event.preventDefault();
		highlighted = Math.max(0, highlighted - 1);
		showHighlighted();
	} else if (event.key === "Enter" && open) {
		event.preventDefault();
		const row = shown[highlighted];
		if (row) choose(row);
	} else if (event.key === "Escape" && open) {
		// Only close the list; a dialog around the picker must stay open.
		event.stopPropagation();
		open = false;
	}
}
</script>

<div class="relative">
	{#if selected && !open}
		<div
			class="flex min-h-11 items-center gap-2 rounded-md border px-3 py-1.5 {invalid
				? 'border-rose-400'
				: 'border-slate-300'} {disabled ? 'bg-slate-100' : 'bg-white'}"
		>
			<Icon name={isPerson ? "user" : "link"} size={16} class="text-slate-500" />
			<div class="min-w-0 flex-1">
				<p class="truncate text-sm font-medium text-slate-900">{name(selected)}</p>
				{#if sub(selected)}
					<p class="truncate text-xs text-slate-500">{sub(selected)}</p>
				{/if}
			</div>
			{#if !disabled}
				<button
					type="button"
					class="min-h-9 cursor-pointer rounded px-2 text-xs font-medium text-teal-800 hover:bg-teal-50"
					onclick={() => void change()}
				>
					Ganti
				</button>
				<button
					type="button"
					class="grid size-9 cursor-pointer place-items-center rounded text-slate-500 hover:bg-slate-100"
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
				aria-activedescendant={open && shown[highlighted] ? `${id}-option-${highlighted}` : undefined}
				aria-autocomplete="list"
				aria-label={label}
				aria-invalid={invalid ? "true" : undefined}
				aria-describedby={describedBy}
				autocomplete="off"
				{disabled}
			 class={searchClass}
				placeholder={placeholder ?? (isPerson ? "Cari nama atau nomor induk…" : "Ketik untuk mencari…")}
				bind:value={query}
				onfocus={() => clearTimeout(blurTimer)}
				onclick={() => (open = true)}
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
			{@attach intoView}
			role="listbox"
			class="absolute z-30 mt-1 max-h-72 w-full overflow-auto rounded-md border border-slate-200 bg-white py-1 shadow-lg"
		>
			{#each shown as row, index (row.id)}
				<li id="{id}-option-{index}" role="option" aria-selected={index === highlighted} tabindex="-1">
					<button
						type="button"
						class="flex w-full cursor-pointer flex-col items-start px-3 py-2 text-left text-sm {index ===
						highlighted
							? 'bg-teal-50'
							: 'hover:bg-slate-50'}"
						onmousedown={(e) => e.preventDefault()}
						onclick={() => choose(row)}
					>
						<span class="font-medium text-slate-900">{name(row)}</span>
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
						{query.trim()
							? `Tidak ada yang cocok dengan "${query.trim()}".`
							: (emptyText ?? "Belum ada data untuk dipilih.")}
					{/if}
				</li>
			{/each}
		</ul>
	{/if}
	{#if offered === 0 && !open}<p class="mt-1 text-sm text-amber-800">{emptyText}</p>{/if}
</div>
