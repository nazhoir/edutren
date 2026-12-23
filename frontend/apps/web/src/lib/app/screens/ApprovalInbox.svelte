<script lang="ts">
// Approval inbox wired to `/api/v1/approvals` and `/api/v1/approvals/{id}/decide`.
import { onMount } from "svelte";
import { session } from "#lib";
import { dateTimeShortId, enumLabel } from "../../shared/core/format";
import { STAGE_LABELS } from "../../shared/modules/governance";
import { moduleByCode } from "../../shared/modules/index";
import {
	Banner,
	Button,
	EmptyState,
	PageHeader,
	StatusBadge,
	Tabs,
} from "../../shared/ui/index";
import { controlClass } from "../../shared/ui/form/control";
import { relationLabel } from "../relationLabels.svelte";
import { viewHref } from "../viewSlugs";

interface ApprovalItem {
	id: string;
	module_code: string;
	entity_id: string;
	stage: string;
	status: string;
	decision_note?: string | null;
	created_at: string;
	requester_id: string;
	target_table?: string | null;
}

/** Table of the record a request is about, by who asked for the decision. */
const SUBJECT_TABLES: Record<string, string> = {
	"expenses:REVIEW": "mod_expense_claims",
	"time_off:LEAVE": "mod_leave_requests",
	"invoicing:ADJUSTMENT": "mod_invoice_adjustments",
	"employees:SK_REVIEW": "hr_sk_documents",
};

function subjectOf(item: ApprovalItem): string | null {
	const table =
		item.target_table ?? SUBJECT_TABLES[`${item.module_code}:${item.stage}`];
	return item.stage === "create" ? null : relationLabel(table, item.entity_id);
}

function stageOf(stage: string): string {
	const label =
		STAGE_LABELS.find((option) => option.value === stage)?.label ??
		enumLabel(stage);
	return label.charAt(0).toUpperCase() + label.slice(1);
}

const { code }: { code: string; viewKey: string } = $props();

let rows = $state<ApprovalItem[]>([]);
let nextCursor = $state<string | null>(null);
let loading = $state(true);
let loadingMore = $state(false);
let busyId = $state<string | null>(null);
let tab = $state<"PENDING" | "APPROVED" | "REJECTED" | "ALL">("PENDING");
let notes = $state<Record<string, string>>({});
let notice = $state<string | null>(null);
let error = $state<string | null>(null);

const filtered = $derived(
	tab === "ALL" ? rows : rows.filter((r) => r.status === tab),
);
const counts = $derived({
	pending: rows.filter((r) => r.status === "PENDING").length,
	approved: rows.filter((r) => r.status === "APPROVED").length,
	rejected: rows.filter((r) => r.status === "REJECTED").length,
});

async function load(more = false) {
	if (more) {
		if (!nextCursor || loadingMore) return;
		loadingMore = true;
	} else {
		loading = true;
		error = null;
	}
	try {
		const query = `limit=100${more && nextCursor ? `&cursor=${encodeURIComponent(nextCursor)}` : ""}`;
		const res = await session.client.apiList<{
			data?: ApprovalItem[];
			meta?: { next_cursor?: string | null };
		}>("/approvals", query);
		const items = Array.isArray(res?.data) ? res.data : [];
		rows = more ? [...rows, ...items] : items;
		nextCursor = res?.meta?.next_cursor ?? null;
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal memuat antrean persetujuan.";
	} finally {
		loading = false;
		loadingMore = false;
	}
}

async function decide(id: string, decision: "APPROVED" | "REJECTED" | "REVISE") {
	busyId = id;
	error = null;
	notice = null;
	try {
		await session.client.apiWrite(`/approvals/${encodeURIComponent(id)}/decide`, {
			method: "POST",
			body: JSON.stringify({
				decision,
				note: notes[id]?.trim() || undefined,
			}),
		});
		notice =
			decision === "APPROVED"
				? "Permintaan disetujui."
				: decision === "REJECTED"
					? "Permintaan ditolak."
					: "Permintaan dikembalikan untuk revisi.";
		await load();
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal memproses keputusan.";
	} finally {
		busyId = null;
	}
}

onMount(() => void load());
</script>

<div class="space-y-4">
	<PageHeader
		title="Kotak masuk persetujuan"
		description="Setujui, minta revisi, atau tolak permintaan lintas modul dalam satu antrean."
		icon="clipboard-check"
	>
		{#snippet actions()}
			<Button size="sm" variant="secondary" icon="refresh" onclick={() => void load()}>Muat ulang</Button>
			<Button size="sm" variant="secondary" href={viewHref(code, "permintaan")}>Semua permintaan</Button>
		{/snippet}
	</PageHeader>

	{#if notice}<Banner tone="success" onDismiss={() => (notice = null)}>{notice}</Banner>{/if}
	{#if error}<Banner tone="danger" onDismiss={() => (error = null)}>{error}</Banner>{/if}

	<div class="grid gap-3 sm:grid-cols-3">
		<div class="rounded-lg border border-amber-200 bg-amber-50/70 p-3">
			<p class="text-xs text-amber-800">Menunggu keputusan</p>
			<p class="text-2xl font-semibold text-amber-950">{counts.pending}</p>
		</div>
		<div class="rounded-lg border border-teal-200 bg-teal-50/70 p-3">
			<p class="text-xs text-teal-800">Disetujui</p>
			<p class="text-2xl font-semibold text-teal-950">{counts.approved}</p>
		</div>
		<div class="rounded-lg border border-slate-200 bg-white p-3">
			<p class="text-xs text-slate-600">Ditolak</p>
			<p class="text-2xl font-semibold text-slate-900">{counts.rejected}</p>
		</div>
	</div>

	<Tabs
		tabs={[
			{ key: "PENDING", label: "Menunggu", count: counts.pending },
			{ key: "APPROVED", label: "Disetujui", count: counts.approved },
			{ key: "REJECTED", label: "Ditolak", count: counts.rejected },
			{ key: "ALL", label: "Semua", count: rows.length },
		]}
		active={tab}
		onChange={(k) => (tab = k as typeof tab)}
	/>

	{#if loading}
		<p class="py-10 text-center text-sm text-slate-500">Memuat permintaan…</p>
	{:else if filtered.length === 0}
		<EmptyState
			icon="clipboard-check"
			title="Tidak ada permintaan"
			description="Belum ada permintaan persetujuan pada tab ini."
		/>
	{:else}
		<ul class="space-y-3">
			{#each filtered as item (item.id)}
				<li class="rounded-xl border border-slate-200 bg-white p-4">
					<div class="flex flex-wrap items-start justify-between gap-2">
						<div>
							<p class="text-sm font-semibold text-slate-900">
								{stageOf(item.stage)} · {moduleByCode(item.module_code)?.label ?? enumLabel(item.module_code)}
							</p>
							{#if subjectOf(item)}
								<p class="text-sm text-slate-800">{subjectOf(item)}</p>
							{/if}
							<p class="text-xs text-slate-600">
								Diajukan {relationLabel("core_users", item.requester_id) ?? "pengguna lain"} · {dateTimeShortId(item.created_at)}
							</p>
							<a
								class="mt-1 inline-flex min-h-6 items-center text-xs font-medium text-teal-800 underline hover:text-teal-950"
								href="{viewHref(code, 'permintaan')}/{item.id}">Lihat isi permintaan</a
							>
						</div>
						<StatusBadge value={item.status} />
					</div>
					{#if item.decision_note}
						<p class="mt-2 rounded bg-slate-50 px-2.5 py-1.5 text-xs text-slate-700">
							Catatan: {item.decision_note}
						</p>
					{/if}
					{#if item.status === "PENDING"}
						<div class="mt-3 flex flex-wrap items-center gap-2">
							<input
								class="{controlClass} min-w-52 flex-1"
								aria-label="Catatan keputusan"
								placeholder="Catatan keputusan (opsional)"
								value={notes[item.id] ?? ""}
								oninput={(e) => (notes[item.id] = e.currentTarget.value)}
							/>
							<Button size="sm" variant="primary" loading={busyId === item.id} onclick={() => void decide(item.id, "APPROVED")}>Setujui</Button>
							<Button size="sm" variant="secondary" loading={busyId === item.id} onclick={() => void decide(item.id, "REVISE")}>Revisi</Button>
							<Button size="sm" variant="danger" loading={busyId === item.id} onclick={() => void decide(item.id, "REJECTED")}>Tolak</Button>
						</div>
					{/if}
				</li>
			{/each}
		</ul>
		{#if nextCursor}
			<div class="flex justify-center">
				<Button size="sm" variant="secondary" loading={loadingMore} onclick={() => void load(true)}>
					Muat lebih banyak
				</Button>
			</div>
		{/if}
	{/if}
</div>
