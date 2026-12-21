<script lang="ts">
// Library circulation desk wired to `/api/v1/library/circulations`.
import { onMount } from "svelte";
import { session } from "#lib";
import { dateId } from "../../shared/core/format";
import {
	Banner,
	Button,
	EmptyState,
	PageHeader,
	StatusBadge,
	Tabs,
} from "../../shared/ui/index";
import { controlMonoClass } from "../../shared/ui/form/control";
import { viewHref } from "../viewSlugs";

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
let tab = $state<"ACTIVE" | "RETURNED" | "ALL">("ACTIVE");
let copyId = $state("");
let studentId = $state("");
let dueOn = $state("");
let loading = $state(true);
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

async function load() {
	loading = true;
	error = null;
	try {
		const res = await session.client.apiList<{ data?: CirculationItem[] }>(
			"/library/circulations",
			"limit=100",
		);
		rows = Array.isArray(res?.data) ? res.data : [];
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal memuat sirkulasi perpustakaan.";
	} finally {
		loading = false;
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
				copy_id: copyId.trim(),
				student_id: studentId.trim(),
				due_on: dueOn,
			}),
		});
		copyId = "";
		studentId = "";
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

	<form class="grid gap-2 rounded-xl border border-slate-200 bg-white p-4 sm:grid-cols-4" onsubmit={borrow}>
		<input class={controlMonoClass} required placeholder="ID Eksemplar (UUID)" bind:value={copyId} />
		<input class={controlMonoClass} required placeholder="ID Peserta Didik (UUID)" bind:value={studentId} />
		<input class={controlMonoClass} type="date" required bind:value={dueOn} />
		<Button type="submit" variant="primary" loading={busy}>Catat pinjam</Button>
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
			<table class="w-full min-w-[580px] text-left text-xs">
				<thead class="bg-slate-50 text-slate-600">
					<tr>
						<th class="px-3 py-2">Eksemplar</th>
						<th class="px-3 py-2">Peminjam</th>
						<th class="px-3 py-2">Pinjam</th>
						<th class="px-3 py-2">Jatuh tempo</th>
						<th class="px-3 py-2">Status</th>
						<th class="px-3 py-2"></th>
					</tr>
				</thead>
				<tbody class="divide-y divide-slate-100">
					{#each filtered as r (r.id)}
						<tr>
							<td class="px-3 py-2 font-mono text-slate-700">{r.copy_id}</td>
							<td class="px-3 py-2 font-mono text-slate-700">{r.student_id}</td>
							<td class="px-3 py-2 text-slate-600">{dateId(r.borrowed_on)}</td>
							<td class="px-3 py-2 text-slate-600">{dateId(r.due_on)}</td>
							<td class="px-3 py-2"><StatusBadge value={r.returned_on ? "RETURNED" : (r.status ?? "BORROWED")} /></td>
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
		{#if rows.length === 100}
			<p class="text-xs text-slate-500">Menampilkan 100 transaksi sirkulasi pertama.</p>
		{/if}
	{/if}
</div>
