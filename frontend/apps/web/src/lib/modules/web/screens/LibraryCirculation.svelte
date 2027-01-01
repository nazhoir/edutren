<script lang="ts">
// Library circulation desk wired to `/api/v1/library/circulations`.
import { onMount } from "svelte";
import { session } from "#lib";
import { dateId, isoDate } from "../../../shared/core/format";
import {
	Banner,
	Button,
	EmptyState,
	PageHeader,
	StatusBadge,
	Tabs,
	stackTable,
} from "../../../shared/ui/index";
import { controlClass } from "../../../shared/ui/form/control";
import EntityPicker from "../../../app/data/EntityPicker.svelte";
import { relationLabel } from "../../../app/data/relationLabels.svelte";
import { viewHref } from "../../../app/viewSlugs";

interface CirculationItem {
	id: string;
	copy_id: string;
	student_id: string;
	borrowed_on: string;
	due_on: string;
	returned_on?: string | null;
	status?: string;
}

const { code }: { code: string; viewKey: string } = $props();

let rows = $state<CirculationItem[]>([]);
let nextCursor = $state<string | null>(null);
let tab = $state<"ACTIVE" | "RETURNED" | "ALL">("ACTIVE");
let copyId = $state<string | null>(null);
let studentId = $state<string | null>(null);
/** A week from today, the usual loan. */
let dueOn = $state(isoDate(new Date(Date.now() + 7 * 86_400_000)));
let loading = $state(true);
let loadingMore = $state(false);
let busy = $state(false);
let notice = $state<string | null>(null);
let error = $state<string | null>(null);

const filtered = $derived(
	tab === "ALL"
		? rows
		: tab === "RETURNED"
			? rows.filter((r) => Boolean(r.returned_on))
			: rows.filter((r) => !r.returned_on),
);

function loanStatus(loan: CirculationItem): string {
	if (loan.returned_on) return "RETURNED";
	return loan.due_on < isoDate(new Date()) ? "LOANED_OVERDUE" : "LOANED";
}

async function load(more = false) {
	if (more) {
		if (!nextCursor || loadingMore) return;
		loadingMore = true;
	} else {
		loading = true;
		error = null;
	}
	try {
		const qs = `limit=100${more && nextCursor ? `&cursor=${encodeURIComponent(nextCursor)}` : ""}`;
		const res = await session.client.apiList<{
			data?: CirculationItem[];
			meta?: { next_cursor?: string | null };
		}>("/library/circulations", qs);
		const items = Array.isArray(res?.data) ? res.data : [];
		rows = more ? [...rows, ...items] : items;
		nextCursor = res?.meta?.next_cursor ?? null;
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal memuat sirkulasi perpustakaan.";
	} finally {
		loading = false;
		loadingMore = false;
	}
}

async function borrow(e: SubmitEvent) {
	e.preventDefault();
	busy = true;
	error = null;
	notice = null;
	try {
		await session.client.apiWrite("/library/circulations", {
			method: "POST",
			body: JSON.stringify({
				copy_id: copyId,
				student_id: studentId,
				due_on: dueOn,
			}),
		});
		copyId = null;
		studentId = null;
		notice = "Peminjaman berhasil dicatat.";
		await load();
	} catch (err) {
		error = err instanceof Error ? err.message : "Gagal mencatat peminjaman.";
	} finally {
		busy = false;
	}
}

async function returnBook(id: string) {
	busy = true;
	error = null;
	notice = null;
	try {
		await session.client.apiWrite(`/library/circulations/${encodeURIComponent(id)}/return`, {
			method: "POST",
			body: JSON.stringify({}),
		});
		notice = "Pengembalian buku tercatat.";
		await load();
	} catch (err) {
		error = err instanceof Error ? err.message : "Gagal memproses pengembalian.";
	} finally {
		busy = false;
	}
}

onMount(() => void load());
</script>

<div class="space-y-4">
	<PageHeader
		title="Sirkulasi perpustakaan"
		description="Catat peminjaman dan pengembalian eksemplar buku secara cepat."
		icon="book-open"
	>
		{#snippet actions()}
			<Button size="sm" variant="secondary" href={viewHref(code, "katalog")}>Katalog buku</Button>
			<Button size="sm" variant="secondary" href={viewHref(code, "eksemplar")}>Eksemplar</Button>
		{/snippet}
	</PageHeader>

	{#if notice}<Banner tone="success" onDismiss={() => (notice = null)}>{notice}</Banner>{/if}
	{#if error}<Banner tone="danger" onDismiss={() => (error = null)}>{error}</Banner>{/if}

	<form
		class="grid gap-3 rounded-xl border border-slate-200 bg-white p-4 md:grid-cols-[minmax(0,1.4fr)_minmax(0,1.2fr)_minmax(0,0.8fr)_auto] md:items-end"
		onsubmit={borrow}
	>
		<div>
			<label class="mb-1.5 block text-sm font-medium text-slate-800" for="loan-copy">Buku</label>
			<EntityPicker
				id="loan-copy"
				table="lib_book_copies"
				value={copyId}
				placeholder="Cari judul atau pindai barcode…"
				onChange={(value) => (copyId = value)}
			/>
		</div>
		<div>
			<label class="mb-1.5 block text-sm font-medium text-slate-800" for="loan-student">Peminjam</label>
			<EntityPicker
				id="loan-student"
				table="mod_students"
				value={studentId}
				onChange={(value) => (studentId = value)}
			/>
		</div>
		<div>
			<label class="mb-1.5 block text-sm font-medium text-slate-800" for="loan-due">Kembali paling lambat</label>
			<input id="loan-due" class={controlClass} type="date" required bind:value={dueOn} />
		</div>
		<Button type="submit" variant="primary" loading={busy} reason={!copyId ? "Pilih bukunya dulu" : !studentId ? "Pilih peminjamnya dulu" : !dueOn ? "Isi tanggal kembali" : null}>Catat pinjam</Button>
	</form>

	<Tabs
		tabs={[
			{ key: "ACTIVE", label: "Dipinjam", count: rows.filter((r) => !r.returned_on).length },
			{ key: "RETURNED", label: "Dikembalikan", count: rows.filter((r) => Boolean(r.returned_on)).length },
			{ key: "ALL", label: "Semua", count: rows.length },
		]}
		active={tab}
		onChange={(k) => (tab = k as typeof tab)}
	/>

	{#if loading}
		<p class="py-10 text-center text-sm text-slate-500">Memuat sirkulasi…</p>
	{:else if filtered.length === 0}
		<EmptyState icon="book-open" title="Belum ada transaksi" description="Catat peminjaman pertama menggunakan formulir di atas." />
	{:else}
		<div class="overflow-x-auto rounded-xl border border-slate-200 bg-white">
			<table {@attach stackTable} class="w-full min-w-[580px] text-left text-sm">
				<thead class="bg-slate-50 text-xs text-slate-600">
					<tr>
						<th class="px-3 py-2">Buku</th>
						<th class="px-3 py-2">Peminjam</th>
						<th class="px-3 py-2">Pinjam</th>
						<th class="px-3 py-2">Jatuh tempo</th>
						<th class="px-3 py-2">Status</th>
						<th class="px-3 py-2"><span class="sr-only">Aksi</span></th>
					</tr>
				</thead>
				<tbody class="divide-y divide-slate-100">
					{#each filtered as r (r.id)}
						<tr>
							<td class="px-3 py-2 text-slate-900">{relationLabel("lib_book_copies", r.copy_id) ?? "Buku tidak dikenal"}</td>
							<td class="px-3 py-2 text-slate-900">{relationLabel("mod_students", r.student_id) ?? "Peminjam tidak dikenal"}</td>
							<td class="px-3 py-2 text-slate-600">{dateId(r.borrowed_on)}</td>
							<td class="px-3 py-2 text-slate-600">{dateId(r.due_on)}</td>
							<td class="px-3 py-2"><StatusBadge value={loanStatus(r)} /></td>
							<td class="px-3 py-2 text-right">
								{#if !r.returned_on}
									<Button size="sm" variant="primary" loading={busy} onclick={() => void returnBook(r.id)}>Kembalikan</Button>
								{/if}
							</td>
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
		{#if nextCursor}
			<div class="flex justify-center">
				<Button size="sm" variant="secondary" loading={loadingMore} onclick={() => void load(true)}>
					Muat lebih banyak
				</Button>
			</div>
		{/if}
	{/if}
</div>
