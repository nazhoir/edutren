<script lang="ts">
// Bulk billing overview wired to `/api/v1/invoicing`.
import { onMount } from "svelte";
import { session } from "#lib";
import { dateId, rupiah } from "../../shared/core/format";
import {
	Banner,
	Button,
	EmptyState,
	PageHeader,
	StatusBadge,
} from "../../shared/ui/index";
import { searchClass } from "../../shared/ui/form/control";
import { viewHref } from "../viewSlugs";

interface InvoiceItem {
	id: string;
	invoice_number?: string;
	student_id?: string;
	total_minor?: number;
	paid_minor?: number;
	channel?: string | null;
	created_at?: string;
	status?: string;
}

const { code }: { code: string; viewKey: string } = $props();

let rows = $state<InvoiceItem[]>([]);
let query = $state("");
let filterStatus = $state("ALL");
let loading = $state(true);
let error = $state<string | null>(null);

const filtered = $derived.by(() => {
	const term = query.trim().toLowerCase();
	return rows.filter((r) => {
		if (filterStatus !== "ALL" && r.status !== filterStatus) return false;
		if (!term) return true;
		return `${r.invoice_number ?? ""} ${r.student_id ?? ""} ${r.status ?? ""}`
			.toLowerCase()
			.includes(term);
	});
});
const totalDue = $derived(
	rows.reduce((sum, r) => sum + Math.max(0, (r.total_minor ?? 0) - (r.paid_minor ?? 0)), 0),
);
const totalPaid = $derived(rows.reduce((sum, r) => sum + (r.paid_minor ?? 0), 0));
const overdueCount = $derived(rows.filter((r) => r.status === "OVERDUE").length);

async function load() {
	loading = true;
	error = null;
	try {
		const res = await session.client.apiList<{ data?: InvoiceItem[] }>(
			"/invoicing",
			"limit=100",
		);
		rows = Array.isArray(res?.data) ? res.data : [];
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal memuat data tagihan.";
	} finally {
		loading = false;
	}
}

onMount(() => void load());
</script>

<div class="space-y-4">
	<PageHeader
		title="Tagihan massal"
		description="Pantau ringkasan tagihan aktif, tunggakan, dan realisasi pembayaran sebelum menerbitkan tagihan baru."
		icon="receipt"
	>
		{#snippet actions()}
			<Button size="sm" variant="secondary" icon="refresh" onclick={() => void load()}>Muat ulang</Button>
			<Button size="sm" variant="primary" href={viewHref(code, "tagihan")}>Buat / kelola tagihan</Button>
		{/snippet}
	</PageHeader>

	{#if error}<Banner tone="danger" onDismiss={() => (error = null)}>{error}</Banner>{/if}

	<div class="grid gap-3 sm:grid-cols-3">
		<div class="rounded-lg border border-slate-200 bg-white p-3">
			<p class="text-xs text-slate-500">Total terbayar</p>
			<p class="text-xl font-semibold text-teal-900">{rupiah(totalPaid)}</p>
		</div>
		<div class="rounded-lg border border-amber-200 bg-amber-50/70 p-3">
			<p class="text-xs text-amber-800">Sisa tagihan</p>
			<p class="text-xl font-semibold text-amber-950">{rupiah(totalDue)}</p>
		</div>
		<div class="rounded-lg border border-red-200 bg-red-50/70 p-3">
			<p class="text-xs text-red-800">Menunggak (OVERDUE)</p>
			<p class="text-xl font-semibold text-red-950">{overdueCount}</p>
		</div>
	</div>

	<div class="flex flex-wrap gap-2">
		<input type="search" bind:value={query} placeholder="Cari nomor tagihan atau ID siswa…" class="{searchClass} min-w-60 flex-1" />
		<select class="rounded-lg border border-slate-300 bg-white px-3 text-sm" bind:value={filterStatus}>
			<option value="ALL">Semua status</option>
			<option value="DRAFT">Draf</option>
			<option value="SENT">Terkirim</option>
			<option value="PARTIAL">Sebagian</option>
			<option value="PAID">Lunas</option>
			<option value="OVERDUE">Menunggak</option>
		</select>
	</div>

	{#if loading}
		<p class="py-10 text-center text-sm text-slate-500">Memuat tagihan…</p>
	{:else if filtered.length === 0}
		<EmptyState icon="receipt" title="Belum ada tagihan" description="Gunakan tombol Buat / kelola tagihan untuk menerbitkan tagihan." />
	{:else}
		<div class="overflow-x-auto rounded-xl border border-slate-200 bg-white">
			<table class="w-full min-w-[560px] text-left text-xs">
				<thead class="bg-slate-50 text-slate-600">
					<tr>
						<th class="px-3 py-2">Nomor</th>
						<th class="px-3 py-2">Total</th>
						<th class="px-3 py-2">Terbayar</th>
						<th class="px-3 py-2">Tanggal terbit</th>
						<th class="px-3 py-2">Status</th>
					</tr>
				</thead>
				<tbody class="divide-y divide-slate-100">
					{#each filtered as r (r.id)}
						<tr>
							<td class="px-3 py-2 font-mono text-slate-900">{r.invoice_number || r.id}</td>
							<td class="px-3 py-2 text-slate-800">{rupiah(r.total_minor ?? 0)}</td>
							<td class="px-3 py-2 text-teal-800">{rupiah(r.paid_minor ?? 0)}</td>
							<td class="px-3 py-2 text-slate-600">{r.created_at ? dateId(r.created_at) : "–"}</td>
							<td class="px-3 py-2"><StatusBadge value={r.status ?? "DRAFT"} /></td>
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
		{#if rows.length === 100}
			<p class="text-xs text-slate-500">Menampilkan 100 tagihan pertama. Buka kelola tagihan untuk melihat semua data.</p>
		{/if}
	{/if}
</div>
