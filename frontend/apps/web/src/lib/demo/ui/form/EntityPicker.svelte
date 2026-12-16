<script lang="ts">
	// Pemilih entitas (combobox ARIA): cari dengan nama/NIK/kode, bukan mengetik UUID.
	import { maskNik } from "../../core/format";
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { titleOf } from "../../data/titles";
	import Icon from "../Icon.svelte";

	interface Props {
		id: string;
		table: string;
		value: unknown;
		onChange: (value: string | null) => void;
		placeholder?: string;
		disabled?: boolean;
		invalid?: boolean;
		describedBy?: string;
		filter?: (row: Row) => boolean;
	}

	const { id, table, value, onChange, placeholder = "Ketik untuk mencari…", disabled = false, invalid = false, describedBy, filter }: Props = $props();

	let query = $state("");
	let open = $state(false);
	let highlighted = $state(0);
	const selected = $derived(value ? db.get(table, value) : undefined);
	const isPerson = $derived(["mod_students", "mod_employees", "core_persons", "mod_applicants"].includes(table));

	function sub(row: Row): string {
		const parts: string[] = [];
		if (row.nis) parts.push(`NIS ${String(row.nis)}`);
		if (row.nik) parts.push(`NIK ${maskNik(row.nik)}`);
		if (row.position) parts.push(String(row.position));
		if (row.grade && table === "mod_students") parts.push(String(row.grade));
		if (row.code && !row.nik) parts.push(String(row.code));
		if (row.status && table !== "mod_students") parts.push(String(row.status));
		return parts.join(" · ");
	}

	const results = $derived.by(() => {
		const q = query.trim().toLowerCase();
		const rows = db.all(table).filter((r) => (filter ? filter(r) : true) && r._archived !== true);
		const matched = q
			? rows.filter((r) => `${titleOf(table, r)} ${String(r.nik ?? "")} ${String(r.nis ?? "")} ${String(r.code ?? "")} ${String(r.nisn ?? "")}`.toLowerCase().includes(q))
			: rows;
		return matched.slice(0, 8);
	});

	function choose(row: Row | null) {
		onChange(row ? row.id : null);
		query = "";
		open = false;
	}

	function onKey(event: KeyboardEvent) {
		if (event.key === "ArrowDown") {
			event.preventDefault();
			open = true;
			highlighted = Math.min(results.length - 1, highlighted + 1);
		} else if (event.key === "ArrowUp") {
			event.preventDefault();
			highlighted = Math.max(0, highlighted - 1);
		} else if (event.key === "Enter" && open) {
			event.preventDefault();
			const row = results[highlighted];
			if (row) choose(row);
		} else if (event.key === "Escape") {
			open = false;
		}
	}
</script>

<div class="relative">
	{#if selected && !open}
		<div class="flex min-h-11 items-center gap-2 rounded-md border bg-white px-3 py-1.5 {invalid ? 'border-rose-400' : 'border-slate-300'} {disabled ? 'bg-slate-50' : ''}">
			<Icon name={isPerson ? "user" : "link"} size={16} class="text-slate-500" />
			<div class="min-w-0 flex-1">
				<p class="truncate text-sm font-medium text-slate-900">{titleOf(table, selected)}</p>
				{#if sub(selected)}<p class="truncate text-xs text-slate-500">{sub(selected)}</p>{/if}
			</div>
			{#if !disabled}
				<button type="button" class="rounded px-2 py-1 text-xs font-medium text-teal-800 hover:bg-teal-50" onclick={() => (open = true)}>Ganti</button>
				<button type="button" class="grid size-8 place-items-center rounded text-slate-500 hover:bg-slate-100" aria-label="Kosongkan pilihan" onclick={() => choose(null)}><Icon name="x" size={15} /></button>
			{/if}
		</div>
	{:else}
		<div class="relative">
			<Icon name="search" size={16} class="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-slate-400" />
			<input
				{id}
				type="text"
				role="combobox"
				aria-expanded={open}
				aria-controls="{id}-list"
				aria-autocomplete="list"
				aria-invalid={invalid ? "true" : undefined}
				aria-describedby={describedBy}
				autocomplete="off"
				{disabled}
				class="min-h-11 w-full rounded-md border bg-white py-2 pr-3 pl-9 text-sm {invalid ? 'border-rose-400' : 'border-slate-300'} disabled:bg-slate-50"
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
		<ul id="{id}-list" role="listbox" class="absolute z-30 mt-1 max-h-72 w-full overflow-auto rounded-md border border-slate-200 bg-white py-1 shadow-lg">
			{#each results as row, i (row.id)}
				<li role="option" aria-selected={i === highlighted}>
					<button type="button" class="flex w-full flex-col items-start px-3 py-2 text-left text-sm {i === highlighted ? 'bg-teal-50' : 'hover:bg-slate-50'}" onmousedown={(e) => e.preventDefault()} onclick={() => choose(row)}>
						<span class="font-medium text-slate-900">{titleOf(table, row)}</span>
						{#if sub(row)}<span class="text-xs text-slate-500">{sub(row)}</span>{/if}
					</button>
				</li>
			{:else}
				<li class="px-3 py-3 text-sm text-slate-600">
					Tidak ada yang cocok dengan “{query}”.
					{#if isPerson && /^\d{16}$/.test(query.trim())}<span class="mt-1 block text-xs text-slate-500">NIK belum terdaftar; lengkapi data orang di form ini (nama, tanggal lahir) agar dibuat otomatis.</span>{/if}
				</li>
			{/each}
		</ul>
	{/if}
</div>
