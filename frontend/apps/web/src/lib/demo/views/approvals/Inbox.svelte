<script lang="ts">
	// Kotak masuk persetujuan: daftar + panel keputusan, langkah berjenjang, setujui massal.
	import { dateTimeId, relative, rupiah } from "../../core/format";
	import { enumLabel } from "../../core/labels";
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { scoped } from "../../data/scope";
	import { refLabel, titleOf } from "../../data/titles";
	import { APPROVAL_ENTITY, actionsFor, approvalStepRoles, availableActions, canDecide, type RowAction } from "../../data/workflows";
	import { detailHref, moduleByCode } from "../../modules/registry";
	import { demo } from "../../state/demo.svelte";
	import { ApiError, createQuery } from "../../state/query.svelte";
	import ActionDialog from "../../ui/ActionDialog.svelte";
	import Button from "../../ui/Button.svelte";
	import EmptyState from "../../ui/EmptyState.svelte";
	import Icon from "../../ui/Icon.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";
	import Tabs from "../../ui/Tabs.svelte";
	import Timeline from "../../ui/Timeline.svelte";
	import type { CustomViewProps } from "../index";

	const { module, view }: CustomViewProps = $props();
	let tab = $state("PENDING");
	let moduleFilter = $state("");
	let selectedId = $state<string | null>(null);
	let checked = $state<string[]>([]);
	let action = $state<RowAction | null>(null);
	let actionRows = $state<Row[]>([]);
	const ENTITY_TABLE = APPROVAL_ENTITY;

	const query = createQuery(() => {
		if (!demo.can("APPROVE")) throw new ApiError(403, "PERMISSION_DENIED", `Peran ${demo.roleLabel} tidak dapat memutuskan persetujuan (izin APPROVE).`);
		const statuses = tab === "DONE" ? ["APPROVED", "REJECTED", "CANCELLED"] : [tab];
		return scoped("mod_approval_requests", (r) => statuses.includes(String(r.status)) && (!moduleFilter || r.module_code === moduleFilter)).sort((a, b) => String(b.created_at).localeCompare(String(a.created_at)));
	});
	const counts = $derived({ PENDING: scoped("mod_approval_requests", (r) => r.status === "PENDING").length, REVISION_REQUESTED: scoped("mod_approval_requests", (r) => r.status === "REVISION_REQUESTED").length, DONE: scoped("mod_approval_requests", (r) => ["APPROVED", "REJECTED", "CANCELLED"].includes(String(r.status))).length });
	const selected = $derived.by(() => {
		const row = selectedId ? db.get("mod_approval_requests", selectedId) : (query.data?.[0] ?? undefined);
		return row ? { ...row } : undefined;
	});
	const steps = $derived(selected ? approvalStepRoles(selected) : []);
	const entity = $derived(selected && ENTITY_TABLE[String(selected.module_code)] ? db.get(ENTITY_TABLE[String(selected.module_code)] as string, selected.entity_id) : undefined);
	const approveAction = actionsFor("mod_approval_requests").find((a) => a.key === "approve") ?? null;

	function amountOf(r: Row): string {
		const table = ENTITY_TABLE[String(r.module_code)];
		const e = table ? db.get(table, r.entity_id) : undefined;
		if (!e) return "";
		if (e.amount_minor) return rupiah(e.amount_minor);
		if (e.total_minor) return rupiah(e.total_minor);
		if (e.start_date) return `${e.start_date} – ${e.end_date}`;
		return "";
	}
</script>

<PageHeader title={view.label} description="Keputusan Anda diteruskan ke modul asal (outbox): klaim dibayar, cuti tercatat, SK terbit, penyesuaian tagihan diterapkan." icon="inbox" crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: module.label, href: `/demo/admin/modules/${module.code}` }, { label: view.label }]}>
	{#snippet actions()}
		<label class="sr-only" for="ib-mod">Modul</label>
		<select id="ib-mod" bind:value={moduleFilter} class="min-h-11 rounded-md border border-slate-300 bg-white px-3 text-sm"><option value="">Semua modul</option>{#each Object.keys(ENTITY_TABLE) as code}<option value={code}>{moduleByCode(code)?.label}</option>{/each}</select>
	{/snippet}
</PageHeader>

<Tabs tabs={[{ key: "PENDING", label: "Menunggu keputusan", count: counts.PENDING }, { key: "REVISION_REQUESTED", label: "Perlu revisi", count: counts.REVISION_REQUESTED }, { key: "DONE", label: "Selesai", count: counts.DONE }]} active={tab} onChange={(k) => { tab = k; selectedId = null; checked = []; }} />

<QueryView {query} skeleton="list">
	{#snippet empty()}
		<EmptyState icon="check-circle" title={tab === "PENDING" ? "Semua sudah diputuskan" : "Tidak ada permintaan"} description={tab === "PENDING" ? "Tidak ada permintaan yang menunggu giliran Anda." : "Belum ada permintaan pada tab ini."} />
	{/snippet}
	{#snippet children(rows)}
		{#if tab === "PENDING" && checked.length && approveAction}
			<div class="mb-3 flex items-center gap-2 rounded-lg border border-teal-200 bg-teal-50 px-3 py-2"><span class="text-sm font-medium text-teal-900">{checked.length} dipilih</span><div class="ml-auto flex gap-2"><Button size="sm" variant="primary" icon="check" onclick={() => { actionRows = rows.filter((r) => checked.includes(r.id) && canDecide(r)); action = approveAction; }}>Setujui terpilih</Button><Button size="sm" variant="ghost" onclick={() => (checked = [])}>Batal</Button></div></div>
		{/if}
		<div class="grid gap-4 lg:grid-cols-[22rem_1fr]">
			<ul class="max-h-[70svh] space-y-2 overflow-y-auto pr-1" aria-label="Daftar permintaan">
				{#each rows as r (r.id)}
					<li class="flex items-stretch gap-2 rounded-lg border bg-white {selected?.id === r.id ? 'border-teal-500 ring-1 ring-teal-500' : 'border-slate-200'}">
						{#if tab === "PENDING"}<label class="flex items-center pl-3"><input type="checkbox" class="size-4 accent-teal-700" checked={checked.includes(r.id)} onchange={() => (checked = checked.includes(r.id) ? checked.filter((x) => x !== r.id) : [...checked, r.id])} aria-label="Pilih permintaan" /></label>{/if}
						<button type="button" class="min-w-0 flex-1 p-3 text-left" onclick={() => (selectedId = r.id)} aria-pressed={selected?.id === r.id}>
							<div class="flex items-center justify-between gap-2"><span class="truncate text-sm font-medium text-slate-900">{moduleByCode(String(r.module_code))?.label ?? r.module_code}</span><StatusBadge value={r.status} /></div>
							<p class="mt-0.5 truncate text-xs text-slate-600">{refLabel("core_users", r.requester_id)} · {amountOf(r)}</p>
							<p class="mt-0.5 text-[11px] text-slate-500">{relative(r.created_at)} · langkah {r.current_step}</p>
						</button>
					</li>
				{/each}
			</ul>
			{#if selected}
				{@const acts = availableActions("mod_approval_requests", selected).filter((a) => demo.can(a.permission) && a.permission === "APPROVE")}
				<section class="rounded-lg border border-slate-200 bg-white p-4 sm:p-5" aria-label="Detail permintaan">
					<div class="flex flex-wrap items-start justify-between gap-3">
						<div><h2 class="text-lg font-semibold text-slate-900">{titleOf("mod_approval_requests", selected)}</h2><p class="text-sm text-slate-600">Diajukan {refLabel("core_users", selected.requester_id)} · {dateTimeId(selected.created_at)}</p></div>
						<StatusBadge value={selected.status} size="md" />
					</div>
					<ol class="mt-4 flex flex-wrap items-center gap-2 text-xs" aria-label="Langkah persetujuan">
						{#each steps as approver, i (i)}
							{@const order = i + 1}
							{@const state = selected.status === "APPROVED" || Number(selected.current_step) > order ? "done" : Number(selected.current_step) === order && selected.status === "PENDING" ? "now" : "next"}
							{#if i > 0}<li aria-hidden="true" class="text-slate-300">→</li>{/if}
							<li class="inline-flex items-center gap-1.5 rounded-full px-2.5 py-1 ring-1 ring-inset {state === 'done' ? 'bg-emerald-50 text-emerald-800 ring-emerald-200' : state === 'now' ? 'bg-teal-700 text-white ring-teal-700' : 'bg-white text-slate-600 ring-slate-200'}" aria-current={state === "now" ? "step" : undefined}>{#if state === "done"}<Icon name="check" size={13} />{/if}Langkah {order}: {approver}</li>
						{/each}
					</ol>
					{#if entity}
						{@const table = ENTITY_TABLE[String(selected.module_code)] as string}
						<div class="mt-4 rounded-md bg-slate-50 p-3 text-sm">
							<p class="text-xs font-medium text-slate-500">Data yang diajukan</p>
							<p class="mt-0.5 font-medium text-slate-900">{titleOf(table, entity)}</p>
							{#if entity.note || entity.reason}<p class="mt-1 text-slate-700">“{entity.note ?? entity.reason}”</p>{/if}
							{#if entity.receipt_key}<p class="mt-1 inline-flex items-center gap-1 text-slate-700"><Icon name="paperclip" size={14} />Nota: {entity.receipt_number ?? entity.receipt_key}</p>{/if}
							{#if detailHref(table, entity.id)}<a href={detailHref(table, entity.id)} class="mt-2 inline-flex items-center gap-1 text-teal-800 hover:underline">Buka data <Icon name="arrow-right" size={14} /></a>{/if}
						</div>
					{:else if selected.feature_key}
						<div class="mt-4 rounded-md bg-slate-50 p-3 text-sm">
							<p class="text-xs font-medium text-slate-500">Perubahan yang diajukan</p>
							<p class="mt-0.5 font-medium text-slate-900">{selected.title}</p>
							<p class="mt-1 text-slate-700">Aksi {enumLabel(selected.action)} pada fitur <span class="font-mono text-xs">{selected.feature_key}</span>; diterapkan setelah seluruh langkah disetujui.</p>
						</div>
					{/if}
					{#if selected.decision_note}<p class="mt-3 rounded-md border border-slate-200 p-3 text-sm"><span class="text-xs font-medium text-slate-500">Catatan keputusan</span><br />{selected.decision_note}</p>{/if}
					{#if acts.length}
						<div class="mt-4 flex flex-wrap gap-2">{#each acts as a (a.key)}<Button variant={a.tone === "danger" ? "danger" : a.tone === "neutral" ? "secondary" : "primary"} onclick={() => { actionRows = [selected]; action = a; }}>{a.label}</Button>{/each}</div>
					{:else if selected.status === "PENDING"}
						<p class="mt-4 text-sm text-slate-600">Menunggu keputusan langkah {selected.current_step}: {steps[Number(selected.current_step ?? 1) - 1] ?? "penyetuju"}.</p>
					{:else}
						<p class="mt-4 text-sm text-slate-600">Status {enumLabel(selected.status)} — tidak ada keputusan yang perlu diambil.</p>
					{/if}
					<h3 class="mt-6 mb-2 text-sm font-semibold">Riwayat</h3>
					<Timeline entityId={selected.id} limit={8} />
				</section>
			{/if}
		</div>
	{/snippet}
</QueryView>

<ActionDialog table="mod_approval_requests" rows={actionRows} {action} onClose={() => (action = null)} onDone={() => (checked = [])} />
