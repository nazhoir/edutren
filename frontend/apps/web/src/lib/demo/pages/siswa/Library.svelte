<script lang="ts">
	// Perpustakaan siswa: OPAC (ketersediaan), pinjaman saya (jatuh tempo, denda), e-book (baca tercatat).
	import { DEMO_TODAY, dateId, rupiah } from "../../core/format";
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { refLabel } from "../../data/titles";
	import { createQuery, perform } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import Dialog from "../../ui/Dialog.svelte";
	import Icon from "../../ui/Icon.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";
	import Tabs from "../../ui/Tabs.svelte";

	let tab = $state("pinjaman");
	let q = $state("");
	let reading = $state<Row | null>(null);
	let page = $state(1);
	const me = db.persona.studentId;
	const loans = createQuery(() => db.where("lib_circulations", (c) => c.student_id === me).sort((a, b) => String(b.borrowed_on).localeCompare(String(a.borrowed_on))));
	const catalog = $derived(db.all("lib_catalog_books").filter((b) => !q.trim() || `${String(b.title)} ${String(b.author)}`.toLowerCase().includes(q.trim().toLowerCase())));
	const available = (bookId: string) => db.count("lib_book_copies", (c) => c.book_id === bookId && c.status === "AVAILABLE");

	async function read(e: Row) {
		reading = e;
		page = 1;
		await perform(() => db.insert("lib_ebook_read_logs", { ebook_id: e.id, student_id: me, read_at: new Date().toISOString() }));
	}
</script>

<PageHeader title="Perpustakaan" description="Pinjam di meja sirkulasi dengan kartu; maksimal 3 buku selama 14 hari." icon="library" crumbs={[{ label: "Beranda", href: "/demo/student" }, { label: "Perpustakaan" }]} />

<Tabs tabs={[{ key: "pinjaman", label: "Pinjaman saya" }, { key: "katalog", label: "Katalog" }, { key: "ebook", label: "E-book" }]} active={tab} onChange={(k) => (tab = k)} />

{#if tab === "pinjaman"}
	<QueryView query={loans} skeleton="list" emptyTitle="Belum pernah meminjam" emptyDescription="Riwayat peminjaman buku akan tampil di sini.">
		{#snippet children(rows)}
			{@const overdue = rows.filter((r) => r.status === "OVERDUE")}
			{#if overdue.length}<div class="mb-3"><Banner tone="danger" title="{overdue.length} buku terlambat">Denda Rp 1.000/hari. Kembalikan segera agar dapat meminjam lagi.</Banner></div>{/if}
			<ul class="space-y-2">
				{#each rows as c (c.id)}
					{@const late = c.status !== "RETURNED" ? Math.max(0, Math.round((DEMO_TODAY.getTime() - new Date(`${c.due_on}T00:00:00+07:00`).getTime()) / 86_400_000)) : 0}
					<li class="flex flex-wrap items-center gap-3 rounded-lg border border-slate-200 bg-white p-4">
						<Icon name="book" size={20} class="text-slate-400" />
						<span class="min-w-0 flex-1"><span class="block font-medium">{refLabel("lib_book_copies", c.copy_id).split(" · ")[1]}</span><span class="text-xs text-slate-500">Dipinjam {dateId(c.borrowed_on)} · kembali {c.returned_on ? dateId(c.returned_on) : `paling lambat ${dateId(c.due_on)}`}</span></span>
						{#if late}<span class="text-sm font-medium text-rose-700">Denda {rupiah(late * 1_000_00)}</span>{:else if Number(c.fine_amount_minor)}<span class="text-xs text-slate-600">Denda dibayar {rupiah(c.fine_amount_minor)}</span>{/if}
						<StatusBadge value={c.status} />
					</li>
				{/each}
			</ul>
		{/snippet}
	</QueryView>
{:else if tab === "katalog"}
	<div class="relative mb-3"><Icon name="search" size={16} class="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-slate-400" /><input type="search" bind:value={q} placeholder="Cari judul atau pengarang" aria-label="Cari buku" class="min-h-11 w-full rounded-md border border-slate-300 py-2 pr-3 pl-9 text-sm" /></div>
	<ul class="grid gap-2 sm:grid-cols-2">
		{#each catalog as b (b.id)}
			{@const n = available(b.id)}
			<li class="rounded-lg border border-slate-200 bg-white p-3"><p class="font-medium">{b.title}</p><p class="text-xs text-slate-600">{b.author} · {b.publisher} {b.published_year} · DDC {b.ddc}</p><p class="mt-1 text-xs {n ? 'text-emerald-700' : 'text-rose-700'}">{n ? `${n} eksemplar tersedia` : "Sedang dipinjam semua"}</p></li>
		{:else}
			<li class="text-sm text-slate-600">Tidak ada buku yang cocok dengan “{q}”.</li>
		{/each}
	</ul>
{:else}
	<ul class="grid gap-2 sm:grid-cols-2">
		{#each db.all("lib_ebooks") as e (e.id)}
			<li class="flex items-center gap-3 rounded-lg border border-slate-200 bg-white p-3"><span class="grid size-10 place-items-center rounded bg-slate-100 text-xs font-semibold text-slate-600">{e.format}</span><span class="min-w-0 flex-1 truncate font-medium">{e.title}</span><Button size="sm" icon="book-open" onclick={() => read(e)}>Baca</Button></li>
		{/each}
	</ul>
{/if}

<Dialog open={!!reading} title={String(reading?.title ?? "")} description="Pembaca e-book (pratinjau) · aktivitas baca tercatat untuk literasi" size="lg" onClose={() => (reading = null)}>
	<article class="min-h-64 rounded-md bg-amber-50/40 p-6 font-serif leading-relaxed text-slate-800">
		<p class="text-xs text-slate-500">Halaman {page}</p>
		<p class="mt-2">Lorem ipsum tidak dipakai di sini: ini halaman contoh e-book “{reading?.title}”. Isi asli dimuat dari berkas {String(reading?.format ?? "").toUpperCase()} yang dilindungi (tidak dapat diunduh bila lisensi terbatas).</p>
	</article>
	{#snippet footer()}<Button icon="chevron-left" reason={page === 1 ? "Halaman pertama." : null} onclick={() => page--}>Sebelumnya</Button><Button iconRight="chevron-right" onclick={() => page++}>Berikutnya</Button>{/snippet}
</Dialog>
