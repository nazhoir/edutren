<script lang="ts">
	import { goto } from "$app/navigation";
	import { page } from "$app/state";
	import { columnLabel, enumLabel } from "../core/labels";
	import type { Row } from "../core/types";
	import { archiveRow, deleteRow, getRow, isPending } from "../data/api";
	import { db } from "../data/db.svelte";
	import { enumValues, SCHEMA } from "../data/schema";
	import { writeBlockedReason } from "../data/scope";
	import { titleOf } from "../data/titles";
	import { availableActions, statusField, type RowAction } from "../data/workflows";
	import { detailFields, fieldFor, listColumns } from "../modules/fields";
	import { childrenOf, type RegisteredModule, viewForTable } from "../modules/registry";
	import type { ViewConfig } from "../modules/types";
	import { demo } from "../state/demo.svelte";
	import { ApiError, createQuery, perform } from "../state/query.svelte";
	import { PANELS } from "../views/panels";
	import ActionDialog from "../ui/ActionDialog.svelte";
	import Banner from "../ui/Banner.svelte";
	import Button from "../ui/Button.svelte";
	import CellValue from "../ui/CellValue.svelte";
	import DataTable from "../ui/DataTable.svelte";
	import Dialog from "../ui/Dialog.svelte";
	import EmptyState from "../ui/EmptyState.svelte";
	import PageHeader from "../ui/PageHeader.svelte";
	import QueryView from "../ui/QueryView.svelte";
	import StatusBadge from "../ui/StatusBadge.svelte";
	import StatusFlow from "../ui/StatusFlow.svelte";
	import Tabs from "../ui/Tabs.svelte";
	import Timeline from "../ui/Timeline.svelte";

	interface Props {
		module: RegisteredModule;
		view: ViewConfig;
		id: string;
	}

	const { module, view, id }: Props = $props();
	// Tab awal dapat ditautkan langsung: ?tab=panel | riwayat | child:<tabel>:<fk>.
	let tab = $state(page.url.searchParams.get("tab") ?? "ringkasan");
	let dialogAction = $state<RowAction | null>(null);
	let confirmDelete = $state(false);
	let busy = $state(false);

	const field = $derived(statusField(view.table));
	const base = $derived(`/demo/admin/modules/${module.code}/${view.key}`);
	const canRead = $derived(demo.canFeature(view, "view"));
	const canEdit = $derived(demo.canFeature(view, "edit"));
	const canDelete = $derived(demo.canFeature(view, "delete"));

	const query = createQuery(() => {
		if (!demo.isActive(module.code)) throw new ApiError(403, "MODULE_NOT_ACTIVE", `Modul ${module.label} belum dipasang.`);
		if (!canRead) throw new ApiError(403, "PERMISSION_DENIED", `Peran ${demo.roleLabel} tidak memiliki akses lihat pada ${view.label.toLowerCase()}.`);
		return getRow(view.table, id);
	});

	const fields = $derived(detailFields(view));
	const childTabs = $derived(childrenOf(view));
	const panel = $derived(view.detailPanel ? PANELS[view.detailPanel] : undefined);

	function tabsFor(row: Row) {
		return [
			{ key: "ringkasan", label: "Ringkasan" },
			...(panel ? [{ key: "panel", label: panel.label }] : []),
			...childTabs.map((c) => ({ key: `child:${c.table}:${c.fk}`, label: c.label, count: db.count(c.table, (r) => r[c.fk] === row.id) })),
			{ key: "riwayat", label: "Riwayat", count: db.count("core_audit_logs", (r) => r.entity_id === row.id) },
		];
	}

	function childRows(table: string, fk: string, row: Row): Row[] {
		return db.where(table, (r) => r[fk] === row.id);
	}

	function childColumns(table: string, names?: string[]) {
		const target = viewForTable(table);
		const pseudo: ViewConfig = target?.view ?? { key: table, table, label: table, singular: table };
		if (!names) return listColumns(pseudo);
		return names.map((n) => SCHEMA[table]?.columns.find((c) => c.name === n)).filter((c) => !!c).map((c) => fieldFor(pseudo, c!));
	}

	async function remove() {
		busy = true;
		const res = await perform(() => deleteRow(view, id), { success: () => "" });
		busy = false;
		confirmDelete = false;
		if (!res.ok) return;
		if (isPending(res.value)) {
			demo.toast("Menunggu persetujuan", "info", res.value.message);
			return;
		}
		demo.toast(`${view.singular} dihapus.`, "success");
		await goto(base);
	}

	async function toggleArchive(row: Row) {
		await perform(() => archiveRow(view, id, !row._archived), { success: row._archived ? `${view.singular} dipulihkan.` : `${view.singular} diarsipkan.` });
	}
</script>

<QueryView {query} skeleton="detail">
	{#snippet children(row)}
		{@const rowActions = availableActions(view.table, row, field ?? "status").filter((a) => demo.can(a.permission))}
		{@const editBlocked = view.editBlocked?.(row) ?? null}
		{@const deleteBlocked = view.deleteBlocked?.(row) ?? null}
		{@const writeReason = writeBlockedReason(view.table, row)}
		<PageHeader
			title={titleOf(view.table, row)}
			description={view.singular}
			icon={view.icon ?? module.icon}
			crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: module.label, href: `/demo/admin/modules/${module.code}` }, { label: view.label, href: base }, { label: titleOf(view.table, row) }]}
		>
			{#snippet meta()}
				{#if field}<StatusBadge value={row[field]} size="md" />{/if}
				{#if row._archived}<StatusBadge value="ARCHIVED" size="md" />{/if}
				<span class="text-xs text-slate-500">ID {row.id.slice(0, 8)}…</span>
			{/snippet}
			{#snippet actions()}
				{#each rowActions as a (a.key)}
					<Button variant={a.tone === "danger" ? "danger" : a.tone === "neutral" ? "secondary" : "primary"} reason={a.blocked?.(row) ?? null} onclick={() => (dialogAction = a)}>{a.label}</Button>
				{/each}
				{#if !view.readonly && canEdit}
					<Button icon="edit" href={editBlocked || writeReason ? undefined : `${base}/${row.id}/ubah`} reason={editBlocked ?? writeReason}>Ubah</Button>
				{/if}
				{#if view.archivable && canEdit}
					<Button icon="archive" reason={writeReason} onclick={() => toggleArchive(row)}>{row._archived ? "Pulihkan" : "Arsipkan"}</Button>
				{/if}
				{#if !view.readonly && canDelete && view.deleteBlocked !== undefined}
					<Button variant="danger" icon="trash" reason={deleteBlocked ?? writeReason} onclick={() => (confirmDelete = true)}>Hapus</Button>
				{/if}
				<Button variant="ghost" icon="printer" onclick={() => window.print()} label="Cetak halaman" />
			{/snippet}
		</PageHeader>

		{#if view.sensitive}<div class="mb-4"><Banner tone="warning" icon="lock" title="Data sensitif">{view.sensitive} Pembukaan halaman ini tercatat di log audit.</Banner></div>{/if}
		{#if editBlocked && !view.readonly}<div class="mb-4"><Banner tone="info" title="Terkunci">{editBlocked}</Banner></div>{/if}

		<Tabs tabs={tabsFor(row)} active={tab} onChange={(k) => (tab = k)} label="Bagian detail" />

		{#if tab === "ringkasan"}
			<div class="grid gap-4 lg:grid-cols-[1fr_20rem]">
				<section class="rounded-lg border border-slate-200 bg-white p-4 sm:p-5" aria-label="Data">
					<dl class="grid gap-x-6 gap-y-4 sm:grid-cols-2">
						{#each fields as f (f.name)}
							<div class={f.kind === "textarea" || f.kind === "richtext" || f.kind === "json" ? "sm:col-span-2" : ""}>
								<dt class="flex items-center gap-1.5 text-xs font-medium text-slate-500">{f.label}{#if demo.showTargets && (f.column as { target?: boolean } | undefined)?.target}<span class="rounded bg-violet-100 px-1 text-[10px] font-semibold text-violet-800 uppercase">target</span>{/if}</dt>
								<dd class="mt-0.5 text-sm text-slate-900"><CellValue field={f} {row} /></dd>
							</div>
						{/each}
					</dl>
				</section>
				<aside class="space-y-4">
					{#if field}<StatusFlow table={view.table} states={enumValues(view.table, field)} current={String(row[field])} />{/if}
					<section class="rounded-lg border border-slate-200 bg-white p-4 text-sm">
						<h3 class="font-semibold text-slate-900">Info sistem</h3>
						<dl class="mt-2 space-y-1.5 text-slate-700">
							<div class="flex justify-between gap-2"><dt class="text-slate-500">Tabel</dt><dd class="font-mono text-xs">{view.table}</dd></div>
							<div class="flex justify-between gap-2"><dt class="text-slate-500">Modul</dt><dd>{module.label}</dd></div>
							{#if row.created_at}<div class="flex justify-between gap-2"><dt class="text-slate-500">{columnLabel("created_at")}</dt><dd><CellValue field={{ name: "created_at", label: "", kind: "datetime", required: false }} {row} /></dd></div>{/if}
							{#if field}<div class="flex justify-between gap-2"><dt class="text-slate-500">Status</dt><dd>{enumLabel(row[field])}</dd></div>{/if}
						</dl>
					</section>
				</aside>
			</div>
		{:else if tab === "panel" && panel}
			<panel.component {row} {view} {module} />
		{:else if tab === "riwayat"}
			<section class="rounded-lg border border-slate-200 bg-white p-4 sm:p-5"><Timeline entityId={row.id} /></section>
		{:else}
			{#each childTabs as c (c.table + c.fk)}
				{#if tab === `child:${c.table}:${c.fk}`}
					{@const target = viewForTable(c.table)}
					{@const rows = childRows(c.table, c.fk, row)}
					<div class="mb-3 flex items-center justify-between gap-2">
						<p class="text-sm text-slate-600">{rows.length} {c.label.toLowerCase()}</p>
						{#if c.create && canEdit && target && !target.view.readonly && demo.canFeature(target.view, "create")}
							<Button size="sm" variant="primary" icon="plus" href="/demo/admin/modules/{target.module.code}/{target.view.key}/baru?{c.fk}={row.id}&kembali={encodeURIComponent(`${base}/${row.id}`)}">Tambah {c.label.toLowerCase()}</Button>
						{/if}
					</div>
					{#if rows.length}
						<DataTable table={c.table} columns={childColumns(c.table, c.columns)} {rows} caption={c.label} href={target ? (r) => `/demo/admin/modules/${target.module.code}/${target.view.key}/${r.id}` : undefined} statusField={statusField(c.table)} />
					{:else}
						<EmptyState compact icon="inbox" title="Belum ada {c.label.toLowerCase()}" description="Data terkait akan muncul di sini." />
					{/if}
				{/if}
			{/each}
		{/if}

		<ActionDialog table={view.table} rows={[row]} action={dialogAction} onClose={() => (dialogAction = null)} />
		<Dialog open={confirmDelete} title="Hapus {view.singular.toLowerCase()}?" description={titleOf(view.table, row)} size="sm" onClose={() => (confirmDelete = false)}>
			<p class="text-sm text-slate-700">Data yang dihapus tidak dapat dipulihkan. Riwayat audit tetap disimpan.</p>
			{#snippet footer()}
				<Button onclick={() => (confirmDelete = false)}>Batal</Button>
				<Button variant="danger" icon="trash" loading={busy} onclick={remove}>Hapus permanen</Button>
			{/snippet}
		</Dialog>
	{/snippet}
</QueryView>
