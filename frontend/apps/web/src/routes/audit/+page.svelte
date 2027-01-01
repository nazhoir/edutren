<script lang="ts">
import { controlClass, searchClass } from "../../lib/shared/ui/form/control";
// Log audit aplikasi nyata.

import { onMount } from "svelte";
import { session } from "#lib";
import { auditSubject } from "../../lib/app/data/auditSubject";
import { gotoLogin } from "../../lib/app/shell/navigation";
import { dateTimeId } from "../../lib/shared/core/format";
import { auditActionLabel } from "../../lib/shared/core/labels";
import { MODULES } from "../../lib/modules/registry";
import Banner from "../../lib/shared/ui/Banner.svelte";
import Button from "../../lib/shared/ui/Button.svelte";
import Dialog from "../../lib/shared/ui/Dialog.svelte";
import EmptyState from "../../lib/shared/ui/EmptyState.svelte";
import Icon from "../../lib/shared/ui/Icon.svelte";
import PageHeader from "../../lib/shared/ui/PageHeader.svelte";
import { stackTable } from "../../lib/shared/ui/stackTable";

type AuditLog = {
	id: string;
	actor_user_id?: string | null;
	/** The administrator who did it from the actor's account. */
	actor_name?: string | null;
	impersonator_user_id?: string | null;
	impersonator_name?: string | null;
	action: string;
	entity_table?: string | null;
	entity_id?: string | null;
	ip_address?: string | null;
	created_at: string;
};

let items = $state<AuditLog[]>([]);
let q = $state("");
let moduleFilter = $state("");
/** Next page cursor (`meta.next_cursor`); `null` = no more. */
let nextCursor = $state<string | null>(null);
let loadingMore = $state(false);
let loading = $state(true);
let error = $state<string | null>(null);
let selected = $state<AuditLog | null>(null);

function actorOf(log: AuditLog): string {
	if (!log.actor_user_id) return "Sistem";
	const actor = log.actor_name ?? "Pengguna yang sudah dihapus";
	if (!log.impersonator_user_id) return actor;
	const admin = log.impersonator_name ?? "Admin yang sudah dihapus";
	return `${admin} (masuk sebagai ${actor})`;
}

const filtered = $derived.by(() => {
	const term = q.trim().toLowerCase();
	return items.filter((log) => {
		const subject = auditSubject(log.entity_table);
		if (moduleFilter && subject.module !== moduleFilter) return false;
		if (!term) return true;
		return `${subject.moduleLabel} ${subject.data ?? ""} ${log.action} ${auditActionLabel(log.action)} ${actorOf(log)}`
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
	description="Setiap perubahan data tercatat otomatis dan tidak bisa dihapus."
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
			placeholder="Cari aksi, modul, atau data…"
			aria-label="Cari log audit"
		 class={searchClass}
		/>
	</div>
	<label class="sr-only" for="au-mod">Modul</label>
	<select id="au-mod" bind:value={moduleFilter} class="{controlClass} sm:w-60">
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
	<EmptyState icon="history" title="Tidak ada log audit" description="Perubahan data pada ruang kerja ini akan tercatat otomatis." />
{:else}
	<div class="overflow-x-auto rounded-lg border border-slate-200 bg-white">
		<table {@attach stackTable} class="w-full min-w-[700px] text-sm">
			<caption class="sr-only">Log audit</caption>
			<thead class="bg-slate-50 text-left text-xs font-semibold text-slate-600 uppercase">
				<tr>
					<th class="px-3 py-2.5">Waktu</th>
					<th class="px-3 py-2.5">Modul</th>
					<th class="px-3 py-2.5">Aksi</th>
					<th class="px-3 py-2.5">Data</th>
					<th class="px-3 py-2.5">Pelaku</th>
					<th class="px-3 py-2.5"><span class="sr-only">Detail</span></th>
				</tr>
			</thead>
			<tbody class="divide-y divide-slate-100">
				{#each filtered as log (log.id)}
					{@const subject = auditSubject(log.entity_table)}
					<tr class="hover:bg-slate-50">
						<td class="px-3 py-2 whitespace-nowrap text-slate-600">{dateTimeId(log.created_at)}</td>
						<td class="px-3 py-2">
							<span class="rounded bg-teal-50 px-2 py-0.5 text-xs font-medium text-teal-900">
								{subject.moduleLabel}
							</span>
						</td>
						<td class="px-3 py-2 text-slate-900" title={log.action}>
							{auditActionLabel(log.action)}
						</td>
						<td class="px-3 py-2 text-slate-600">{subject.data ?? "-"}</td>
						<td class="px-3 py-2 text-slate-900">{actorOf(log)}</td>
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
				<dd>{auditSubject(selected.entity_table).moduleLabel}</dd>
			</div>
			{#if selected.actor_user_id}
				<div>
					<dt class="text-xs text-slate-500">Pelaku</dt>
					<dd>
						{actorOf(selected)}
					</dd>
				</div>
			{/if}
			{#if selected.ip_address}
				<div>
					<dt class="text-xs text-slate-500">Alamat IP</dt>
					<dd class="font-mono text-xs">{selected.ip_address}</dd>
				</div>
			{/if}
		</dl>
		<details class="mt-4 text-xs text-slate-600">
			<summary class="flex min-h-10 cursor-pointer items-center font-medium text-slate-700">Rincian untuk tim teknis</summary>
			<dl class="space-y-1 font-mono break-all">
				<div>Aksi: {selected.action}</div>
				<div>Tabel: {selected.entity_table ?? "-"}</div>
			</dl>
		</details>
	{/if}
</Dialog>
