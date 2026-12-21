<script lang="ts">
// CMS Page Builder panel for `cms_pages`: manage blocks and publish status.
import { session } from "#lib";
import type { Row } from "../shared/core/index";
import Banner from "../shared/ui/Banner.svelte";
import Button from "../shared/ui/Button.svelte";
import { controlClass, controlMonoClass } from "../shared/ui/form/control";
import StatusBadge from "../shared/ui/StatusBadge.svelte";

interface BlockItem {
	id: string;
	page_id: string;
	block_type: string;
	position: number;
	content: Record<string, unknown>;
}

const { row }: { code: string; viewKey: string; row: Row } = $props();

const pageId = $derived(String(row.id ?? ""));
let blocks = $state<BlockItem[]>([]);
let blockType = $state("hero");
let heading = $state("");
let body = $state("");
let position = $state(1);
let loading = $state(true);
let busy = $state(false);
let notice = $state<string | null>(null);
let error = $state<string | null>(null);
let loadSeq = 0;

async function load() {
	if (!pageId) return;
	const seq = ++loadSeq;
	loading = true;
	error = null;
	try {
		const res = await session.client.apiList<{ data?: BlockItem[] }>(
			`/website/pages/${encodeURIComponent(pageId)}/blocks`,
			"limit=100",
		);
		if (seq !== loadSeq) return;
		blocks = Array.isArray(res?.data) ? res.data : [];
		position = blocks.length + 1;
	} catch (e) {
		if (seq !== loadSeq) return;
		error = e instanceof Error ? e.message : "Gagal memuat blok halaman.";
	} finally {
		if (seq === loadSeq) loading = false;
	}
}

async function addBlock(e: SubmitEvent) {
	e.preventDefault();
	if (!pageId) return;
	busy = true;
	error = null;
	notice = null;
	try {
		await session.client.apiWrite(`/website/pages/${encodeURIComponent(pageId)}/blocks`, {
			method: "POST",
			body: JSON.stringify({
				block_type: blockType,
				position: Number(position) || blocks.length + 1,
				content: { title: heading.trim(), text: body.trim() },
			}),
		});
		heading = "";
		body = "";
		notice = "Blok konten ditambahkan.";
		await load();
	} catch (err) {
		error = err instanceof Error ? err.message : "Gagal menambah blok konten.";
	} finally {
		busy = false;
	}
}

$effect(() => {
	void pageId;
	void load();
});
</script>

<section class="space-y-3 rounded-xl border border-slate-200 bg-white p-4">
	<div class="flex flex-wrap items-center justify-between gap-2">
		<div>
			<h2 class="text-base font-semibold text-slate-900">Penyusun blok halaman (CMS)</h2>
			<p class="text-xs text-slate-600">Susun blok banner, teks, gambar, statistik, berita, atau galeri untuk halaman ini.</p>
		</div>
		<StatusBadge value={String(row.status ?? "DRAFT")} />
	</div>

	{#if notice}<Banner tone="success" onDismiss={() => (notice = null)}>{notice}</Banner>{/if}
	{#if error}<Banner tone="danger" onDismiss={() => (error = null)}>{error}</Banner>{/if}

	<form class="grid gap-2 rounded-lg border border-slate-200 bg-slate-50 p-3 sm:grid-cols-4" onsubmit={addBlock}>
		<select class={controlClass} bind:value={blockType}>
			<option value="hero">Banner utama</option>
			<option value="text">Teks</option>
			<option value="image">Gambar</option>
			<option value="stats">Statistik</option>
			<option value="posts">Daftar berita</option>
			<option value="cta">Ajakan bertindak</option>
			<option value="gallery">Galeri</option>
		</select>
		<input class={controlClass} placeholder="Judul blok" bind:value={heading} />
		<input class={controlClass} placeholder="Isi / URL singkat" bind:value={body} />
		<div class="flex gap-2">
			<input class="{controlMonoClass} w-16" type="number" min="1" bind:value={position} aria-label="Urutan" />
			<Button type="submit" size="sm" variant="primary" loading={busy}>Tambah</Button>
		</div>
	</form>

	{#if loading}
		<p class="py-4 text-xs text-slate-500">Memuat blok…</p>
	{:else if blocks.length === 0}
		<p class="py-3 text-xs text-slate-500">Belum ada blok konten. Tambahkan blok pertama di atas.</p>
	{:else}
		<ol class="space-y-2">
			{#each blocks as b (b.id)}
				<li class="rounded-lg border border-slate-200 p-3">
					<div class="flex items-center justify-between gap-2">
						<span class="text-xs font-semibold text-teal-800 uppercase">#{b.position} · {b.block_type}</span>
						<span class="font-mono text-[11px] text-slate-400">{b.id.slice(0, 8)}</span>
					</div>
					<pre class="mt-1 overflow-x-auto rounded bg-slate-50 p-2 font-mono text-[11px] text-slate-700">{JSON.stringify(b.content, null, 2)}</pre>
				</li>
			{/each}
		</ol>
	{/if}
</section>
