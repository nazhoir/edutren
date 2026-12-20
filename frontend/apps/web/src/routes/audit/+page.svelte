<script lang="ts">
import { searchClass } from "../../lib/shared/ui/form/control";
// Log audit aplikasi nyata.

import { onMount } from "svelte";
import { session } from "#lib";
import { goto } from "$app/navigation";
import { gotoLogin } from "../../lib/app/navigation";
import { dateTimeId } from "../../lib/shared/core/format";
import { auditActionLabel } from "../../lib/shared/core/labels";
import { MODULES, moduleByCode } from "../../lib/shared/modules/registry";
import Banner from "../../lib/shared/ui/Banner.svelte";
import Button from "../../lib/shared/ui/Button.svelte";
import Dialog from "../../lib/shared/ui/Dialog.svelte";
import EmptyState from "../../lib/shared/ui/EmptyState.svelte";
import Icon from "../../lib/shared/ui/Icon.svelte";
import PageHeader from "../../lib/shared/ui/PageHeader.svelte";

type AuditLog = {
	id: string;
	actor_user_id?: string | null;
	module_code?: string | null;
	action: string;
	entity?: string | null;
	entity_id?: string | null;
	ip_address?: string | null;
	detail?: string | null;
	created_at: string;
};

let items = $state<AuditLog[]>([]);
let q = $state("");
let moduleFilter = $state("");
/** Cursor halaman berikutnya (`meta.next_cursor`); `null` = sudah habis. */
let nextCursor = $state<string | null>(null);
let loadingMore = $state(false);
let loading = $state(true);
let error = $state<string | null>(null);
let selected = $state<AuditLog | null>(null);

const filtered = $derived.by(() => {
	const term = q.trim().toLowerCase();
	return items.filter((log) => {
		const mod = log.module_code ?? "core";
		if (moduleFilter && mod !== moduleFilter) return false;
		if (!term) return true;
		return `${mod} ${log.action} ${auditActionLabel(log.action)} ${log.entity ?? ""} ${log.detail ?? ""}`
			.toLowerCase()
			.includes(term);
	});
});

async function load() {
	if (!session.hasSession()) {
		await gotoLogin();
		return;
	}
	loading = true;
	error = null;
	try {
		const body = await session.client.auditLogsPage("limit=200");
		items = body.data as unknown as AuditLog[];
		nextCursor = body.meta?.next_cursor ?? null;
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal memuat log audit.";
	} finally {
		loading = false;
	}
}

async function loadMore() {
	if (!nextCursor || loadingMore) return;
	loadingMore = true;
	error = null;
	try {
		const body = await session.client.auditLogsPage(
			`limit=200&cursor=${encodeURIComponent(nextCursor)}`,
		);
		items = [...items, ...(body.data as unknown as AuditLog[])];
		nextCursor = body.meta?.next_cursor ?? null;
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal memuat log audit.";
	} finally {
		loadingMore = false;
	}
}

onMount(() => {
	void load();
});
</script>

<svelte:head>
	<title>Log audit · Edutren</title>
</svelte:head>

<PageHeader
	title="Log audit"
	description="Semua aksi tulis modul tercatat oleh gateway (append-only): pelaku, waktu, modul, dan entitas."
	icon="history"
	crumbs={[{ label: "Admin", href: "/" }, { label: "Log audit" }]}
>
	{#snippet actions()}
		<Button icon="refresh" onclick={() => void load()}>Muat ulang</Button>
	{/snippet}
</PageHeader>

{#if error}
	<div class="mb-4"><Banner tone="danger">{error}</Banner></div>
{/if}

<div class="mb-3 flex flex-wrap gap-2">
	<div class="relative min-w-60 flex-1">
		<Icon name="search" size={16} class="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-slate-400" />
		<input
			type="search"
			bind:value={q}
			placeholder="Cari aksi, entitas, atau keterangan…"
			aria-label="Cari log audit"
		 class={searchClass}
		/>
	</div>
	<label class="sr-only" for="au-mod">Modul</label>
	<select id="au-mod" bind:value={moduleFilter} class="min-h-11 rounded-md border border-slate-300 bg-white px-3 text-sm">
		<option value="">Semua modul</option>
		<option value="core">Inti</option>
		{#each MODULES as m (m.code)}
			<option value={m.code}>{m.label}</option>
		{/each}
	</select>
</div>

{#if loading}
	<p class="py-12 text-center text-sm text-slate-500">Memuat log audit…</p>
{:else if filtered.length === 0}
	<EmptyState icon="history" title="Tidak ada log audit" description="Aktivitas tulis pada ruang kerja ini akan tercatat otomatis." />
{:else}
	<div class="overflow-x-auto rounded-lg border border-slate-200 bg-white">
		<table class="w-full min-w-[700px] text-sm">
			<caption class="sr-only">Log audit</caption>
			<thead class="bg-slate-50 text-left text-xs font-semibold text-slate-600 uppercase">
				<tr>
					<th class="px-3 py-2.5">Waktu</th>
					<th class="px-3 py-2.5">Modul</th>
					<th class="px-3 py-2.5">Aksi</th>
					<th class="px-3 py-2.5">Entitas</th>
					<th class="px-3 py-2.5"><span class="sr-only">Detail</span></th>
				</tr>
			</thead>
			<tbody class="divide-y divide-slate-100">
				{#each filtered as log (log.id)}
					{@const modCode = log.module_code ?? "core"}
					<tr class="hover:bg-slate-50">
						<td class="px-3 py-2 whitespace-nowrap text-slate-600">{dateTimeId(log.created_at)}</td>
						<td class="px-3 py-2">
							<span class="rounded bg-teal-50 px-2 py-0.5 text-xs font-medium text-teal-900">
								{modCode === "core" ? "Inti" : (moduleByCode(modCode)?.label ?? modCode)}
							</span>
						</td>
						<td class="px-3 py-2 text-slate-900" title={log.action}>
							{auditActionLabel(log.action)}
						</td>
						<td class="px-3 py-2 font-mono text-xs text-slate-600">{log.entity ?? "-"}</td>
						<td class="px-2 py-1 text-right">
							<Button size="sm" variant="ghost" icon="chevron-right" label="Detail log {auditActionLabel(log.action)}" onclick={() => (selected = log)} />
						</td>
					</tr>
				{/each}
			</tbody>
		</table>
	</div>
	{#if nextCursor}
		<div class="mt-3 flex justify-center">
			<Button icon="chevron-down" disabled={loadingMore} onclick={() => void loadMore()}>
				{loadingMore ? "Memuat…" : "Muat lebih banyak"}
			</Button>
		</div>
	{/if}
{/if}

<Dialog
	open={!!selected}
	title={selected ? auditActionLabel(selected.action) : "Detail audit"}
	description={selected ? dateTimeId(selected.created_at) : ""}
	size="sm"
	onClose={() => (selected = null)}
>
	{#if selected}
		<dl class="space-y-2 text-sm">
			<div>
				<dt class="text-xs text-slate-500">Modul</dt>
				<dd>{selected.module_code ? (moduleByCode(selected.module_code)?.label ?? selected.module_code) : "Inti"}</dd>
			</div>
			<div>
				<dt class="text-xs text-slate-500">Kode aksi</dt>
				<dd class="font-mono text-xs">{selected.action}</dd>
			</div>
			<div>
				<dt class="text-xs text-slate-500">Entitas</dt>
				<dd class="font-mono text-xs">{selected.entity ?? "-"} {selected.entity_id ? `· ${selected.entity_id}` : ""}</dd>
			</div>
			{#if selected.actor_user_id}
				<div>
					<dt class="text-xs text-slate-500">ID Pelaku</dt>
					<dd class="font-mono text-xs">{selected.actor_user_id}</dd>
				</div>
			{/if}
			{#if selected.ip_address}
				<div>
					<dt class="text-xs text-slate-500">Alamat IP</dt>
					<dd class="font-mono text-xs">{selected.ip_address}</dd>
				</div>
			{/if}
		</dl>
	{/if}
</Dialog>
