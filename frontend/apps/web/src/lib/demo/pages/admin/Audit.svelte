<script lang="ts">
	import { dateTimeId } from "../../core/format";
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { refLabel, titleOf } from "../../data/titles";
	import { detailHref, MODULES, moduleByCode } from "../../modules/registry";
	import { demo } from "../../state/demo.svelte";
	import { ApiError, createQuery } from "../../state/query.svelte";
	import Button from "../../ui/Button.svelte";
	import Dialog from "../../ui/Dialog.svelte";
	import Icon from "../../ui/Icon.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";

	let module = $state("");
	let user = $state("");
	let q = $state("");
	let limit = $state(50);
	let open = $state<Row | null>(null);
	const query = createQuery(() => {
		if (!demo.can("MANAGE")) throw new ApiError(403, "PERMISSION_DENIED", "Log audit hanya untuk ADMIN (GET /audit-logs).");
		const term = q.trim().toLowerCase();
		return [...db.all("core_audit_logs")].filter((l) => (!module || l.module_code === module) && (!user || l.user_id === user) && (!term || `${String(l.action)} ${String(l.detail ?? "")}`.toLowerCase().includes(term))).sort((a, b) => String(b.created_at).localeCompare(String(a.created_at)));
	});
	const users = $derived([...new Set(db.all("core_audit_logs").map((l) => String(l.user_id)))]);
</script>

<PageHeader title="Log audit" description="Semua aksi tulis modul tercatat oleh gateway (append-only): pelaku, waktu, IP, entitas." icon="history" crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: "Log audit" }]} />

<div class="mb-3 flex flex-wrap gap-2">
	<div class="relative min-w-60 flex-1"><Icon name="search" size={16} class="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-slate-400" /><input type="search" bind:value={q} placeholder="Cari aksi atau keterangan" aria-label="Cari log" class="min-h-11 w-full rounded-md border border-slate-300 py-2 pr-3 pl-9 text-sm" /></div>
	<label class="sr-only" for="au-mod">Modul</label><select id="au-mod" bind:value={module} class="min-h-11 rounded-md border border-slate-300 bg-white px-3 text-sm"><option value="">Semua modul</option><option value="core">Inti</option>{#each MODULES as m (m.code)}<option value={m.code}>{m.label}</option>{/each}</select>
	<label class="sr-only" for="au-user">Pelaku</label><select id="au-user" bind:value={user} class="min-h-11 rounded-md border border-slate-300 bg-white px-3 text-sm"><option value="">Semua pelaku</option>{#each users as u}<option value={u}>{refLabel("core_users", u)}</option>{/each}</select>
</div>

<QueryView {query} skeleton="table" emptyTitle="Tidak ada log" emptyDescription="Tidak ada aktivitas yang cocok dengan filter.">
	{#snippet children(rows)}
		<div class="overflow-x-auto rounded-lg border border-slate-200 bg-white">
			<table class="w-full min-w-[760px] text-sm">
				<caption class="sr-only">Log audit</caption>
				<thead class="bg-slate-50 text-left text-xs font-semibold text-slate-600 uppercase"><tr><th class="px-3 py-2.5">Waktu</th><th class="px-3 py-2.5">Pelaku</th><th class="px-3 py-2.5">Modul</th><th class="px-3 py-2.5">Aksi</th><th class="px-3 py-2.5">Keterangan</th><th class="px-3 py-2.5">IP</th><th class="px-3 py-2.5"><span class="sr-only">Detail</span></th></tr></thead>
				<tbody>
					{#each rows.slice(0, limit) as l (l.id)}
						<tr class="border-t border-slate-100 hover:bg-slate-50">
							<td class="px-3 py-2 whitespace-nowrap">{dateTimeId(l.created_at)}</td>
							<td class="px-3 py-2">{refLabel("core_users", l.user_id)}</td>
							<td class="px-3 py-2">{l.module_code === "core" ? "Inti" : (moduleByCode(String(l.module_code))?.label ?? l.module_code)}</td>
							<td class="px-3 py-2 font-mono text-xs">{l.action}</td>
							<td class="max-w-xs truncate px-3 py-2 text-slate-600">{l.detail ?? "—"}</td>
							<td class="px-3 py-2 font-mono text-xs text-slate-500">{l.ip_address}</td>
							<td class="px-2 py-1 text-right"><Button size="sm" variant="ghost" icon="chevron-right" label="Detail log {l.action}" onclick={() => (open = l)} /></td>
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
		{#if rows.length > limit}<div class="mt-3 flex justify-center"><Button icon="chevron-down" onclick={() => (limit += 50)}>Muat berikutnya ({rows.length - limit} tersisa)</Button></div>{/if}
	{/snippet}
</QueryView>

<Dialog open={!!open} title={open ? String(open.action) : ""} description={open ? dateTimeId(open.created_at) : ""} size="sm" onClose={() => (open = null)}>
	{#if open}
		{@const href = open.entity && open.entity_id ? detailHref(String(open.entity), open.entity_id) : null}
		<dl class="space-y-2 text-sm">
			<div><dt class="text-xs text-slate-500">Pelaku</dt><dd>{refLabel("core_users", open.user_id)}</dd></div>
			<div><dt class="text-xs text-slate-500">Entitas</dt><dd class="font-mono text-xs">{open.entity} · {String(open.entity_id ?? "—").slice(0, 8)}</dd></div>
			<div><dt class="text-xs text-slate-500">Data</dt><dd>{open.entity && open.entity_id && db.get(String(open.entity), open.entity_id) ? titleOf(String(open.entity), db.get(String(open.entity), open.entity_id)) : "(sudah dihapus)"}</dd></div>
			<div><dt class="text-xs text-slate-500">Keterangan</dt><dd>{open.detail ?? "—"}</dd></div>
			<div><dt class="text-xs text-slate-500">Alamat IP</dt><dd class="font-mono text-xs">{open.ip_address}</dd></div>
		</dl>
		{#if href}<a {href} class="mt-3 inline-flex items-center gap-1 text-sm text-teal-800 hover:underline">Buka data <Icon name="arrow-right" size={14} /></a>{/if}
	{/if}
</Dialog>
