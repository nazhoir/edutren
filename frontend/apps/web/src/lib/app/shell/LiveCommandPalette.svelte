<script lang="ts">
// Global quick search (Ctrl+K) in the real app — searches menus, module screens,
// and students & employees directly from the API without loading the demo memory seed.

import { session } from "#lib";
import { goto } from "$app/navigation";
import { maskNik } from "../../shared/core/index";
import { searchClass } from "../../shared/ui/form/control";
import { Dialog, Icon } from "../../shared/ui/index";
import { viewHref } from "../viewSlugs";

export interface SearchItem {
	label: string;
	sub?: string;
	href: string;
	icon?: string;
}

interface Props {
	open: boolean;
	onClose: () => void;
	links: SearchItem[];
	searchPeople?: boolean;
}

const { open, onClose, links, searchPeople = true }: Props = $props();
let q = $state("");
let index = $state(0);
let people = $state<SearchItem[]>([]);

$effect(() => {
	const term = q.trim();
	if (!open || !searchPeople || term.length < 2) {
		people = [];
		return;
	}
	let cancelled = false;
	const timer = setTimeout(async () => {
		try {
			const [sList, eList] = await Promise.all([
				session.client.studentsSearch(term).catch(() => []),
				session.client.employeesSearch(term).catch(() => []),
			]);
			if (cancelled) return;
			const found: SearchItem[] = [];
			for (const r of sList.slice(0, 4)) {
				found.push({
					label: String(r.full_name ?? "Peserta didik"),
					sub: `Peserta didik · NIK ${maskNik(r.nik)}`,
					href: `${viewHref("students", "siswa")}?id=${encodeURIComponent(String(r.id ?? ""))}`,
					icon: "graduation",
				});
			}
			for (const r of eList.slice(0, 4)) {
				found.push({
					label: String(r.full_name ?? "Pegawai"),
					sub: `Pegawai · NIK ${maskNik(r.nik)}`,
					href: `${viewHref("employees", "pegawai")}?id=${encodeURIComponent(String(r.id ?? ""))}`,
					icon: "user",
				});
			}
			if (!cancelled) people = found;
		} catch {
			if (!cancelled) people = [];
		}
	}, 180);
	return () => {
		cancelled = true;
		clearTimeout(timer);
	};
});

const results = $derived.by(() => {
	const term = q.trim().toLowerCase();
	const matchedLinks = links
		.filter(
			(l) => !term || `${l.label} ${l.sub ?? ""}`.toLowerCase().includes(term),
		)
		.map((l) => ({
			label: l.label,
			sub: l.sub ?? "Menu",
			href: l.href,
			icon: l.icon ?? "arrow-right",
		}));
	return [...matchedLinks, ...people].slice(0, 12);
});

function go(href: string) {
	onClose();
	q = "";
	void goto(href);
}

function onKey(e: KeyboardEvent) {
	if (e.key === "ArrowDown") {
		e.preventDefault();
		index = Math.min(results.length - 1, index + 1);
	} else if (e.key === "ArrowUp") {
		e.preventDefault();
		index = Math.max(0, index - 1);
	} else if (e.key === "Enter") {
		const r = results[index];
		if (r) go(r.href);
	}
}
</script>

<Dialog {open} title="Cari" description="Menu, layar modul, peserta didik, atau pegawai (nama/NIK)." size="lg" {onClose}>
	<div class="relative">
		<Icon name="search" size={16} class="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-slate-400" />
		<input
			type="search"
			bind:value={q}
			oninput={() => (index = 0)}
			onkeydown={onKey}
			placeholder="Ketik nama menu, modul, atau orang…"
			class={searchClass}
			aria-label="Kata kunci pencarian"
		/>
	</div>
	<ul class="mt-3 divide-y divide-slate-100" role="listbox" aria-label="Hasil pencarian">
		{#each results as r, i (r.href + r.label)}
			<li role="option" aria-selected={i === index}>
				<button
					type="button"
					class="flex w-full items-center gap-3 rounded-md px-2 py-2.5 text-left {i === index ? 'bg-teal-50' : 'hover:bg-slate-50'}"
					onclick={() => go(r.href)}
				>
					<span class="grid size-8 place-items-center rounded-md bg-slate-100 text-slate-600">
						<Icon name={r.icon ?? "arrow-right"} size={16} />
					</span>
					<span class="min-w-0 flex-1">
						<span class="block truncate text-sm font-medium text-slate-900">{r.label}</span>
						<span class="block truncate text-xs text-slate-500">{r.sub}</span>
					</span>
					<Icon name="arrow-right" size={15} class="text-slate-400" />
				</button>
			</li>
		{:else}
			<li class="py-8 text-center text-sm text-slate-600">Tidak ada hasil untuk "{q}".</li>
		{/each}
	</ul>
</Dialog>
