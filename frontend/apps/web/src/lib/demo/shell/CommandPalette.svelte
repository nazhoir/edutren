<script lang="ts">
	// Pencarian global (Ctrl+K): menu, modul, dan orang (siswa/pegawai) berdasarkan nama/NIK.
	import { goto } from "$app/navigation";
	import { maskNik } from "../core/format";
	import { db } from "../data/db.svelte";
	import { detailHref, MODULES } from "../modules/registry";
	import { demo } from "../state/demo.svelte";
	import Dialog from "../ui/Dialog.svelte";
	import Icon from "../ui/Icon.svelte";

	interface Props {
		open: boolean;
		onClose: () => void;
		links?: { label: string; href: string; icon?: string }[];
	}

	const { open, onClose, links }: Props = $props();
	let q = $state("");
	let index = $state(0);

	const CORE_LINKS = [
		{ label: "Beranda admin", href: "/demo/admin", icon: "home" },
		{ label: "Pengguna", href: "/demo/admin/users", icon: "users" },
		{ label: "Peran & izin", href: "/demo/admin/roles", icon: "shield" },
		{ label: "Katalog modul", href: "/demo/admin/catalog", icon: "box" },
		{ label: "Domain", href: "/demo/admin/domain", icon: "globe" },
		{ label: "Server", href: "/demo/admin/server", icon: "server" },
		{ label: "Log audit", href: "/demo/admin/audit", icon: "history" },
		{ label: "Ruang kerja", href: "/demo/admin/workspace", icon: "building" },
		{ label: "Pengaturan", href: "/demo/admin/settings", icon: "settings" },
	];

	const results = $derived.by(() => {
		const term = q.trim().toLowerCase();
		const out: { label: string; sub: string; href: string; icon: string }[] = [];
		if (links) {
			for (const link of links) if (!term || link.label.toLowerCase().includes(term)) out.push({ label: link.label, sub: "Menu", href: link.href, icon: link.icon ?? "arrow-right" });
			return out.slice(0, 12);
		}
		for (const link of CORE_LINKS) if (!term || link.label.toLowerCase().includes(term)) out.push({ ...link, sub: "Menu" });
		for (const m of MODULES) {
			if (!demo.isActive(m.code)) continue;
			for (const v of m.views) {
				if (v.hidden) continue;
				if (!term || `${m.label} ${v.label}`.toLowerCase().includes(term)) out.push({ label: v.label, sub: m.label, href: `/demo/admin/modules/${m.code}/${v.key}`, icon: v.icon ?? m.icon });
			}
		}
		if (term.length >= 2) {
			for (const [table, label] of [["mod_students", "Peserta didik"], ["mod_employees", "Pegawai"]] as const) {
				for (const r of db.all(table)) {
					if (`${String(r.full_name)} ${String(r.nik)} ${String(r.nis ?? "")}`.toLowerCase().includes(term)) {
						const href = detailHref(table, r.id);
						if (href) out.push({ label: String(r.full_name), sub: `${label} · NIK ${maskNik(r.nik)}`, href, icon: "user" });
					}
				}
			}
		}
		return out.slice(0, 12);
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

<Dialog {open} title="Cari" description="Menu, modul, peserta didik, atau pegawai (nama/NIK)." size="lg" {onClose}>
	<div class="relative">
		<Icon name="search" size={16} class="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-slate-400" />
		<input type="search" bind:value={q} oninput={() => (index = 0)} onkeydown={onKey} placeholder="Ketik nama menu, modul, atau orang…" class="min-h-11 w-full rounded-md border border-slate-300 py-2 pr-3 pl-9 text-sm" aria-label="Kata kunci pencarian" />
	</div>
	<ul class="mt-3 divide-y divide-slate-100" role="listbox" aria-label="Hasil pencarian">
		{#each results as r, i (r.href + r.label)}
			<li role="option" aria-selected={i === index}>
				<button type="button" class="flex w-full items-center gap-3 rounded-md px-2 py-2.5 text-left {i === index ? 'bg-teal-50' : 'hover:bg-slate-50'}" onclick={() => go(r.href)}>
					<span class="grid size-8 place-items-center rounded-md bg-slate-100 text-slate-600"><Icon name={r.icon} size={16} /></span>
					<span class="min-w-0 flex-1"><span class="block truncate text-sm font-medium text-slate-900">{r.label}</span><span class="block truncate text-xs text-slate-500">{r.sub}</span></span>
					<Icon name="arrow-right" size={15} class="text-slate-400" />
				</button>
			</li>
		{:else}
			<li class="py-8 text-center text-sm text-slate-600">Tidak ada hasil untuk “{q}”.</li>
		{/each}
	</ul>
</Dialog>
