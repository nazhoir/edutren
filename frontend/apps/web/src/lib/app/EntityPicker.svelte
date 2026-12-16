<script lang="ts">
	// Pemilih entitas untuk UI nyata: mencari lewat API (bukan indeks memori demo).
	// Nilai yang disimpan adalah id baris; label dibaca dari endpoint tabel tujuan.
	import { maskNik } from "../demo/core/format";
	import type { Row } from "../demo/core/types";
	import Icon from "../demo/ui/Icon.svelte";
	import { readEndpointForTable, referenceEndpointForTable } from "./adapter";

interface Props {
	id: string;
	/** Tabel tujuan (mis. mod_students). */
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
	["mod_students", "mod_employees", "core_persons", "mod_applicants"].includes(table),
);

let query = $state("");
let open = $state(false);
let loading = $state(false);
let error = $state<string | null>(null);
let rows = $state<Row[]>([]);
let selected = $state<Row | null>(null);
let highlighted = $state(0);
let timer: ReturnType<typeof setTimeout> | undefined;

/** Judul baris dari kolom identitas yang ada. */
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
	if (row.status) parts.push(String(row.status));
	return parts.join(" · ");
}

async function load(term: string) {
	loading = true;
	error = null;
	try {
		// Tabel (`mod_students`) bukan jalur API; petakan ke daftar rujukan ringan
		// (id + label, semua peran) atau daftar penuh bila tabel itu tidak dirujuk.
		const base = referenceEndpointForTable(table) ?? readEndpointForTable(table);
		if (!base) {
			rows = [];
			error = `Pilihan untuk tabel ${table} belum punya endpoint.`;
			return;
		}
		const qs = new URLSearchParams({ limit: String(PAGE) });
		if (term.trim()) qs.set("q", term.trim());
		const res = await fetch(`${base}?${qs.toString()}`, {
			credentials: "same-origin",
			headers: { accept: "application/json" },
		});
		if (!res.ok) {
			throw new Error(
				res.status === 403
					? "Anda tidak berhak membaca data pilihan ini."
					: `Gagal memuat pilihan (${res.status}).`,
			);
		}
		const body = (await res.json()) as { data?: Row[] | { items?: Row[] } };
		const list = Array.isArray(body.data) ? body.data : (body.data?.items ?? []);
		rows = list.filter((row) => row.archived_at == null);
		highlighted = 0;
	} catch (e) {
		rows = [];
		error = e instanceof Error ? e.message : "Gagal memuat pilihan.";
	} finally {
		loading = false;
	}
}

// Muat saat kotak dibuka; ketikan ditunda 250 ms.
$effect(() => {
	void table;
	if (!open) return;
	clearTimeout(timer);
	timer = setTimeout(() => void load(query), 250);
	return () => clearTimeout(timer);
});

// Ambil label baris terpilih meski tidak ada di hasil pencarian.
$effect(() => {
	const current = value ? String(value) : "";
	if (!current) {
		selected = null;
		return;
	}
	if (selected?.id === current) return;
	void (async () => {
		const base = referenceEndpointForTable(table) ?? readEndpointForTable(table);
		if (!base) return;
		try {
			const res = await fetch(`${base}/${encodeURIComponent(current)}`, {
				credentials: "same-origin",
				headers: { accept: "application/json" },
			});
			if (!res.ok) return;
			const body = (await res.json()) as { data?: Row };
			selected = body.data ?? null;
		} catch {
			// label opsional; nilai tetap tersimpan
		}
	})();
});

function choose(row: Row | null) {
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
				class="min-h-11 w-full rounded-md border bg-white py-2 pr-3 pl-9 text-sm {invalid
					? 'border-rose-400'
					: 'border-slate-300'} disabled:bg-slate-50"
				placeholder={isPerson ? "Cari nama, NIK, atau NIS…" : placeholder}
				bind:value={query}
				onfocus={() => (open = true)}
				oninput={() => {
					open = true;
					highlighted = 0;
				}}
				onkeydown={onKey}
				onblur={() => setTimeout(() => (open = false), 150)}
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
