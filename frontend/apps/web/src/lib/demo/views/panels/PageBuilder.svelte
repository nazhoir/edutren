<script lang="ts">
	// Penyusun halaman: pratinjau blok sesuai urutan, ubah urutan, tambah/hapus blok.
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { demo } from "../../state/demo.svelte";
	import Button from "../../ui/Button.svelte";
	import Icon from "../../ui/Icon.svelte";
	import type { PanelProps } from "./index";

	const { row }: PanelProps = $props();
	const blocks = $derived(db.where("cms_page_blocks", (b) => b.page_id === row.id).sort((a, b) => Number(a.position) - Number(b.position)));
	const canEdit = $derived(demo.can("CONTENT_PUBLISH"));
	let newType = $state("text");

	function move(b: Row, dir: -1 | 1) {
		const other = blocks[blocks.indexOf(b) + dir];
		if (!other) return;
		const pos = b.position;
		db.update("cms_page_blocks", b.id, { position: other.position });
		db.update("cms_page_blocks", other.id, { position: pos });
	}

	function add() {
		const content: Record<string, Record<string, unknown>> = { hero: { judul: "Judul baru", sub: "Subjudul" }, text: { isi: "Tulis paragraf di sini." }, stats: { siswa: 0, guru: 0, prestasi: 0 }, cta: { teks: "Daftar sekarang", tautan: "/ppdb" }, image: { berkas: "web/baru.jpg", alt: "" }, posts: { jumlah: 3 } };
		db.insert("cms_page_blocks", { page_id: row.id, block_type: newType, content: content[newType] ?? {}, position: (Number(blocks.at(-1)?.position ?? -1)) + 1 });
		demo.toast("Blok ditambahkan", "success");
	}

	const c = (b: Row) => (b.content ?? {}) as Record<string, unknown>;
</script>

<div class="grid gap-4 lg:grid-cols-[1fr_18rem]">
	<section class="overflow-hidden rounded-lg border border-slate-200 bg-white" aria-label="Pratinjau halaman">
		<div class="flex items-center gap-2 border-b border-slate-200 bg-slate-50 px-3 py-2 text-xs text-slate-500"><Icon name="globe" size={14} />sma.alhikmah.sch.id/{row.slug}</div>
		{#each blocks as b (b.id)}
			<div class="group relative border-b border-dashed border-slate-200">
				{#if b.block_type === "hero"}
					<div class="bg-teal-800 px-6 py-10 text-white"><p class="text-2xl font-semibold">{c(b).judul}</p><p class="mt-1 opacity-90">{c(b).sub}</p></div>
				{:else if b.block_type === "stats"}
					<div class="grid grid-cols-3 gap-2 px-6 py-6 text-center">{#each Object.entries(c(b)) as [k, v]}<div><p class="text-2xl font-semibold text-teal-800">{v}</p><p class="text-xs text-slate-500 capitalize">{k}</p></div>{/each}</div>
				{:else if b.block_type === "cta"}
					<div class="px-6 py-6 text-center"><span class="inline-block rounded-md bg-teal-700 px-4 py-2 text-sm font-medium text-white">{c(b).teks}</span></div>
				{:else if b.block_type === "image"}
					<div class="mx-6 my-4 grid h-32 place-items-center rounded bg-slate-100 text-xs text-slate-500"><Icon name="image" size={22} />{c(b).berkas}</div>
				{:else if b.block_type === "posts"}
					<div class="px-6 py-4 text-sm text-slate-600">[{c(b).jumlah} berita terbaru]</div>
				{:else}
					<p class="px-6 py-4 text-sm text-slate-800">{c(b).isi}</p>
				{/if}
				{#if canEdit}
					<div class="absolute top-1 right-1 hidden gap-1 rounded bg-white/90 p-0.5 shadow group-hover:flex group-focus-within:flex">
						<button type="button" class="grid size-7 place-items-center rounded hover:bg-slate-100" aria-label="Naikkan blok" onclick={() => move(b, -1)}><Icon name="chevron-up" size={14} /></button>
						<button type="button" class="grid size-7 place-items-center rounded hover:bg-slate-100" aria-label="Turunkan blok" onclick={() => move(b, 1)}><Icon name="chevron-down" size={14} /></button>
						<button type="button" class="grid size-7 place-items-center rounded text-rose-700 hover:bg-rose-50" aria-label="Hapus blok" onclick={() => db.remove("cms_page_blocks", b.id)}><Icon name="trash" size={14} /></button>
					</div>
				{/if}
			</div>
		{:else}
			<p class="px-6 py-12 text-center text-sm text-slate-500">Halaman kosong. Tambahkan blok pertama.</p>
		{/each}
	</section>
	<aside class="space-y-3 rounded-lg border border-slate-200 bg-white p-4">
		<h3 class="text-sm font-semibold">Tambah blok</h3>
		<select bind:value={newType} class="min-h-11 w-full rounded-md border border-slate-300 px-3 text-sm" aria-label="Jenis blok">{#each [["hero", "Hero"], ["text", "Paragraf"], ["image", "Gambar"], ["stats", "Statistik"], ["posts", "Berita terbaru"], ["cta", "Ajakan (CTA)"]] as [v, l]}<option value={v}>{l}</option>{/each}</select>
		<Button full icon="plus" reason={canEdit ? null : "Memerlukan izin CONTENT_PUBLISH."} onclick={add}>Tambah</Button>
		<p class="text-xs text-slate-500">Arahkan kursor/fokus ke blok untuk mengubah urutan atau menghapus. Konten HTML dibersihkan saat dirender publik.</p>
	</aside>
</div>
