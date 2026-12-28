<script lang="ts">
// Billing items: what is charged, to whom, and when it is issued.
import { onMount } from "svelte";
import { session } from "#lib";
import { dateLongId, dateTimeId, rupiah } from "../../../shared/core/format";
import {
	Banner,
	Button,
	Dialog,
	EmptyState,
	PageHeader,
	StatusBadge,
} from "../../../shared/ui/index";
import { viewHref } from "../../../app/viewSlugs";
import BillingItemForm from "./BillingItemForm.svelte";
import {
	type AudienceOptions,
	type BillingItem,
	type BillingItemDetail,
	describeAudience,
	describeSchedule,
	type Issued,
} from "./billingItems";

const { code }: { code: string; viewKey: string } = $props();

const PATH = "/invoicing/billing-items";
const canWrite = $derived(
	session.mayWrite("invoicing", "post", "invoicing/billing-items") &&
		(session.isSuperadmin || session.permissions.includes("FINANCE_WRITE")),
);
const acrossInstitutions = $derived(
	session.activeContext?.scope_type === "FOUNDATION",
);

let items = $state<BillingItem[]>([]);
let nextCursor = $state<string | null>(null);
let options = $state<AudienceOptions | null>(null);
let loading = $state(true);
let loadingMore = $state(false);
let loadError = $state<string | null>(null);
let error = $state<string | null>(null);
let notice = $state<string | null>(null);
let detail = $state<BillingItemDetail | null>(null);
let form = $state<{ item: BillingItemDetail | null } | null>(null);
let confirmIssue = $state<BillingItem | null>(null);
let confirmEnd = $state<BillingItem | null>(null);
let busy = $state<string | null>(null);

const message = (e: unknown, fallback: string) =>
	e instanceof Error ? e.message : fallback;

async function load(more = false) {
	if (more) loadingMore = true;
	else loading = true;
	loadError = null;
	try {
		const cursor =
			more && nextCursor ? `&cursor=${encodeURIComponent(nextCursor)}` : "";
		const [page, choices] = await Promise.all([
			session.client.apiList<{
				data?: BillingItem[];
				meta?: { next_cursor?: string | null };
			}>(PATH, `limit=50${cursor}`),
			options && more
				? Promise.resolve({ data: options })
				: session.client.apiList<{ data: AudienceOptions }>(
						"/invoicing/billing-options",
					),
		]);
		items = more ? [...items, ...(page.data ?? [])] : (page.data ?? []);
		nextCursor = page.meta?.next_cursor ?? null;
		options = choices.data;
	} catch (e) {
		loadError = message(e, "Item tagihan gagal dimuat.");
	} finally {
		loading = false;
		loadingMore = false;
	}
}

async function fetchDetail(id: string): Promise<BillingItemDetail | null> {
	busy = id;
	error = null;
	try {
		const res = await session.client.apiGet<{ data: BillingItemDetail }>(
			PATH,
			id,
		);
		return res.data;
	} catch (e) {
		error = message(e, "Item tagihan gagal dibuka.");
		return null;
	} finally {
		busy = null;
	}
}

async function openDetail(id: string) {
	detail = await fetchDetail(id);
}

async function edit(id: string) {
	const item = await fetchDetail(id);
	if (item) form = { item };
	detail = null;
}

function replace(item: BillingItem) {
	items = items.map((i) => (i.id === item.id ? item : i));
}

function saved(item: BillingItem, created: boolean) {
	form = null;
	if (created) {
		items = [item, ...items];
		if (item.schedule.kind === "MANUAL") {
			notice = `${item.name} tersimpan, tetapi belum ditagihkan.`;
			confirmIssue = item;
		} else {
			notice = `${item.name} tersimpan. Terbit pertama ${dateLongId(item.next_run_on)}.`;
		}
	} else {
		replace(item);
		notice = `${item.name} diperbarui.`;
	}
}

async function issue(item: BillingItem) {
	busy = item.id;
	error = null;
	notice = null;
	try {
		const res = await session.client.apiWrite<Issued>(
			`${PATH}/${item.id}/issue`,
			{ method: "POST" },
		);
		const {
			title,
			created,
			already_billed,
			total_minor,
			skipped_institutions,
		} = res.data;
		const skipped =
			skipped_institutions.length > 0
				? ` Dilewati karena modul Tagihan belum aktif: ${skipped_institutions.join(", ")}.`
				: "";
		notice =
			(created > 0
				? `${title}: ${created} tagihan dibuat, total ${rupiah(total_minor)}.${already_billed > 0 ? ` ${already_billed} siswa sudah punya tagihan ini.` : ""}`
				: already_billed > 0
					? `${title}: semua ${already_billed} penerima sudah punya tagihan ini.`
					: `${title}: tidak ada siswa aktif yang cocok, jadi tidak ada tagihan dibuat.`) +
			skipped;
		confirmIssue = null;
		detail = null;
		await load();
	} catch (e) {
		confirmIssue = null;
		error = message(e, "Tagihan gagal diterbitkan.");
	} finally {
		busy = null;
	}
}

async function setStatus(item: BillingItem, status: BillingItem["status"]) {
	busy = item.id;
	error = null;
	notice = null;
	try {
		const res = await session.client.apiWrite<BillingItem>(
			`${PATH}/${item.id}/status`,
			{ method: "POST", body: JSON.stringify({ status }) },
		);
		replace(res.data);
		notice =
			status === "PAUSED"
				? `${item.name} dijeda. Tidak ada tagihan baru sampai dilanjutkan.`
				: status === "ENDED"
					? `${item.name} diakhiri. Tagihan yang sudah terbit tetap berlaku.`
					: `${item.name} dilanjutkan. Terbit berikutnya ${dateLongId(res.data.next_run_on)}.`;
		detail = null;
	} catch (e) {
		error = message(e, "Status item gagal diubah.");
	} finally {
		busy = null;
		confirmEnd = null;
	}
}

const scheduled = (item: BillingItem) => item.schedule.kind !== "MANUAL";
const canIssue = (item: BillingItem) =>
	item.status !== "ENDED" && (!scheduled(item) || item.last_run_on !== null);
const issueLabel = (item: BillingItem) =>
	item.last_run_on ? "Tagih yang belum menerima" : "Terbitkan sekarang";
const STATUS_LABEL = { ACTIVE: "Aktif", PAUSED: "Dijeda", ENDED: "Berakhir" };

onMount(() => void load());
</script>

<div class="space-y-4">
	<PageHeader
		title="Item tagihan"
		description="Buat tagihan seperti SPP atau uang kegiatan, pilih siapa yang ditagih, lalu terbitkan sendiri atau otomatis sesuai jadwal."
		icon="layers"
	>
		{#snippet actions()}
			<Button href={viewHref(code, "tagihan")}>Lihat semua tagihan</Button>
			{#if canWrite && options}
				<Button variant="primary" icon="plus" onclick={() => (form = { item: null })}>Buat item tagihan</Button>
			{/if}
		{/snippet}
	</PageHeader>

	{#if notice}<Banner tone="success" onDismiss={() => (notice = null)}>{notice}</Banner>{/if}
	{#if error}<Banner tone="danger" onDismiss={() => (error = null)}>{error}</Banner>{/if}

	{#if loading && items.length === 0}
		<p class="py-10 text-center text-sm text-slate-600" role="status">Memuat item tagihan…</p>
	{:else if loadError}
		<Banner tone="danger" title="Item tagihan gagal dimuat">
			{loadError}
			{#snippet actions()}<Button size="sm" onclick={() => void load()}>Coba lagi</Button>{/snippet}
		</Banner>
	{:else if items.length === 0}
		<EmptyState
			icon="layers"
			title="Belum ada item tagihan"
			description={canWrite
				? "Satu item bisa menagih seluruh siswa, satu kelas, satu angkatan, atau nama tertentu."
				: "Bendahara belum membuat item tagihan di ruang kerja ini."}
		>
			{#if canWrite}
				<Button variant="primary" icon="plus" onclick={() => (form = { item: null })}>Buat item tagihan</Button>
			{/if}
		</EmptyState>
	{:else}
		<ul class="divide-y divide-slate-200 rounded-lg border border-slate-200 bg-white">
			{#each items as item (item.id)}
				<li class="grid gap-3 p-4 md:grid-cols-[minmax(0,1fr)_auto] md:items-center">
					<div class="min-w-0">
						<div class="flex flex-wrap items-center gap-2">
							<h2 class="text-base font-semibold text-slate-900">{item.name}</h2>
							<span class="tabular-nums text-slate-800">{rupiah(item.amount_minor)}</span>
							{#if item.status !== "ACTIVE"}<StatusBadge value={STATUS_LABEL[item.status]} />{/if}
						</div>
						<p class="mt-1 text-sm text-slate-700">{describeAudience(item.audience, options)}</p>
						<p class="text-sm text-slate-600">
							{describeSchedule(item.schedule)}{#if item.status === "ACTIVE" && item.next_run_on}. Berikutnya {dateLongId(item.next_run_on)}{/if}
						</p>
						<p class="mt-1 text-sm tabular-nums text-slate-600">
							{#if item.invoice_count > 0}
								{item.invoice_count} tagihan terbit, {rupiah(item.paid_minor)} terbayar dari {rupiah(item.billed_minor)}
							{:else}
								Belum ada tagihan terbit
							{/if}
						</p>
					</div>
					<div class="flex flex-wrap gap-2">
						{#if canWrite && canIssue(item)}
							<Button variant={item.last_run_on ? "secondary" : "primary"} loading={busy === item.id} onclick={() => (confirmIssue = item)}>{issueLabel(item)}</Button>
						{/if}
						<Button label="Rincian {item.name}" onclick={() => void openDetail(item.id)}>Rincian</Button>
					</div>
				</li>
			{/each}
		</ul>
		{#if nextCursor}
			<div class="flex justify-center">
				<Button loading={loadingMore} onclick={() => void load(true)}>Muat item berikutnya</Button>
			</div>
		{/if}
	{/if}
</div>

{#if form && options}
	<BillingItemForm {options} item={form.item} {acrossInstitutions} onClose={() => (form = null)} onSaved={saved} />
{/if}

{#if detail}
	{@const item = detail}
	<Dialog open size="lg" title={item.name} description="{rupiah(item.amount_minor)} per siswa, jatuh tempo {item.due_days} hari setelah terbit" onClose={() => (detail = null)}>
		<dl class="grid gap-3 text-sm sm:grid-cols-2">
			<div><dt class="text-slate-600">Yang ditagih</dt><dd class="text-slate-900">{describeAudience(item.audience, options)}</dd></div>
			<div><dt class="text-slate-600">Jadwal</dt><dd class="text-slate-900">{describeSchedule(item.schedule)}</dd></div>
		</dl>
		<h3 class="mt-5 text-sm font-semibold text-slate-900">Riwayat terbit</h3>
		{#if item.runs.length === 0}
			<p class="mt-1 text-sm text-slate-600">Item ini belum pernah terbit.</p>
		{:else}
			<ul class="mt-2 divide-y divide-slate-200 rounded-md border border-slate-200 text-sm">
				{#each item.runs as run (run.id)}
					<li class="px-3 py-2">
						<div class="flex flex-wrap justify-between gap-x-3">
							<span class="font-medium text-slate-900">{run.title}</span>
							<span class="tabular-nums text-slate-800">{run.invoice_count} tagihan, {rupiah(run.total_minor)}</span>
						</div>
						<p class="text-slate-600">{run.automatic ? "Otomatis" : "Diterbitkan sendiri"}, {dateTimeId(run.updated_at)}</p>
						{#if run.last_error}<p class="text-rose-700">Gagal terbit dan akan dicoba lagi: {run.last_error}</p>{/if}
					</li>
				{/each}
			</ul>
		{/if}
		{#snippet footer()}
			{#if canWrite && item.status !== "ENDED"}
				<Button variant="danger" class="mr-auto" onclick={() => { confirmEnd = item; detail = null; }}>Akhiri item</Button>
				{#if scheduled(item)}
					<Button loading={busy === item.id} onclick={() => void setStatus(item, item.status === "PAUSED" ? "ACTIVE" : "PAUSED")}>
						{item.status === "PAUSED" ? "Lanjutkan" : "Jeda"}
					</Button>
				{/if}
				<Button variant="primary" onclick={() => void edit(item.id)}>Ubah item</Button>
			{:else}
				<Button onclick={() => (detail = null)}>Tutup</Button>
			{/if}
		{/snippet}
	</Dialog>
{/if}

{#if confirmIssue}
	{@const item = confirmIssue}
	<Dialog open size="sm" title="Terbitkan {item.name}?" onClose={() => (confirmIssue = null)}>
		<p class="text-sm text-slate-800">
			{rupiah(item.amount_minor)} ditagihkan ke: {describeAudience(item.audience, options)}. Siswa yang sudah punya tagihan {scheduled(item) ? "periode terakhir" : "ini"} dilewati.
		</p>
		<p class="mt-2 text-sm text-slate-600">Tagihan yang terbit hanya dapat dibatalkan satu per satu dengan persetujuan.</p>
		{#snippet footer()}
			<Button onclick={() => (confirmIssue = null)}>Nanti saja</Button>
			<Button variant="primary" loading={busy === item.id} onclick={() => void issue(item)}>Terbitkan tagihan</Button>
		{/snippet}
	</Dialog>
{/if}

{#if confirmEnd}
	{@const item = confirmEnd}
	<Dialog open size="sm" title="Akhiri {item.name}?" onClose={() => (confirmEnd = null)}>
		<p class="text-sm text-slate-800">Item ini tidak menerbitkan tagihan lagi dan tidak dapat dibuka kembali. Tagihan yang sudah terbit tetap berlaku.</p>
		{#snippet footer()}
			<Button onclick={() => (confirmEnd = null)}>Batal</Button>
			<Button variant="danger" loading={busy === item.id} onclick={() => void setStatus(item, "ENDED")}>Akhiri item</Button>
		{/snippet}
	</Dialog>
{/if}
