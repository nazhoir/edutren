<script lang="ts">
// CMS Page Builder panel for `cms_pages`: add, edit, reorder, and delete blocks.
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
let editingId = $state<string | null>(null);
let editType = $state("text");
let editTitle = $state("");
let editText = $state("");
let editExtraJson = $state("");
let loadSeq = 0;

const BLOCK_TYPES = [
	{ value: "hero", label: "Banner utama" },
	{ value: "text", label: "Teks" },
	{ value: "image", label: "Gambar" },
	{ value: "stats", label: "Statistik" },
	{ value: "posts", label: "Daftar berita" },
	{ value: "cta", label: "Ajakan bertindak" },
	{ value: "gallery", label: "Galeri" },
];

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

function startEdit(block: BlockItem) {
	editingId = block.id;
	editType = block.block_type;
	editTitle = typeof block.content?.title === "string" ? block.content.title : "";
	editText = typeof block.content?.text === "string" ? block.content.text : "";
	const rest = { ...(block.content ?? {}) };
	delete rest.title;
	delete rest.text;
	editExtraJson = Object.keys(rest).length > 0 ? JSON.stringify(rest, null, 2) : "";
	error = null;
	notice = null;
}

function cancelEdit() {
	editingId = null;
	editExtraJson = "";
}

async function saveEdit(block: BlockItem) {
	if (!pageId) return;
	busy = true;
	error = null;
	notice = null;
	try {
		let merged: Record<string, unknown> = {};
		if (editExtraJson.trim()) {
			const parsed = JSON.parse(editExtraJson);
			if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) {
				throw new Error("JSON tambahan harus berupa objek.");
			}
			merged = parsed as Record<string, unknown>;
		}
		merged.title = editTitle.trim();
		merged.text = editText.trim();
		await session.client.apiWrite(
			`/website/pages/${encodeURIComponent(pageId)}/blocks/${encodeURIComponent(block.id)}`,
			{
				method: "PATCH",
				body: JSON.stringify({
					block_type: editType,
					content: merged,
				}),
			},
		);
		editingId = null;
		notice = "Blok konten diperbarui.";
		await load();
	} catch (err) {
		error = err instanceof Error ? err.message : "Gagal memperbarui blok konten.";
	} finally {
		busy = false;
	}
}

async function removeBlock(block: BlockItem) {
	if (!pageId) return;
	busy = true;
	error = null;
	notice = null;
	try {
		await session.client.apiWrite(
			`/website/pages/${encodeURIComponent(pageId)}/blocks/${encodeURIComponent(block.id)}`,
			{ method: "DELETE" },
		);
		if (editingId === block.id) editingId = null;
		notice = "Blok konten dihapus.";
		await load();
	} catch (err) {
		error = err instanceof Error ? err.message : "Gagal menghapus blok konten.";
	} finally {
		busy = false;
	}
}

async function moveBlock(index: number, delta: -1 | 1) {
	const target = index + delta;
	if (!pageId || target < 0 || target >= blocks.length) return;
	const next = [...blocks];
	const [item] = next.splice(index, 1);
	next.splice(target, 0, item);
	busy = true;
	error = null;
	notice = null;
	try {
		await session.client.apiWrite(
			`/website/pages/${encodeURIComponent(pageId)}/blocks/reorder`,
			{
				method: "POST",
				body: JSON.stringify({ block_ids: next.map((b) => b.id) }),
			},
		);
		notice = "Urutan blok disimpan.";
		await load();
	} catch (err) {
		error = err instanceof Error ? err.message : "Gagal mengubah urutan blok.";
	} finally {
		busy = false;
	}
}

$effect(() => {
	void pageId;
	editingId = null;
	void load();
});
</script>

<section class="space-y-3 rounded-xl border border-slate-200 bg-white p-4">
	<div class="flex flex-wrap items-center justify-between gap-2">
		<div>
			<h2 class="text-base font-semibold text-slate-900">Penyusun blok halaman (CMS)</h2>
			<p class="text-xs text-slate-600">Tambah, sunting, urutkan, dan hapus blok banner, teks, gambar, statistik, berita, atau galeri untuk halaman ini.</p>
		</div>
		<StatusBadge value={String(row.status ?? "DRAFT")} />
	</div>

	{#if notice}<Banner tone="success" onDismiss={() => (notice = null)}>{notice}</Banner>{/if}
	{#if error}<Banner tone="danger" onDismiss={() => (error = null)}>{error}</Banner>{/if}

	<form class="grid gap-2 rounded-lg border border-slate-200 bg-slate-50 p-3 sm:grid-cols-4" onsubmit={addBlock}>
		<select class={controlClass} bind:value={blockType} aria-label="Jenis blok">
			{#each BLOCK_TYPES as opt (opt.value)}
				<option value={opt.value}>{opt.label}</option>
			{/each}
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
			{#each blocks as b, idx (b.id)}
				<li class="rounded-lg border border-slate-200 p-3">
					<div class="flex flex-wrap items-center justify-between gap-2">
						<span class="text-xs font-semibold text-teal-800 uppercase">#{b.position} · {b.block_type}</span>
						<div class="flex flex-wrap items-center gap-1.5">
							<Button size="sm" variant="ghost" disabled={busy || idx === 0} onclick={() => moveBlock(idx, -1)}>Naik</Button>
							<Button size="sm" variant="ghost" disabled={busy || idx === blocks.length - 1} onclick={() => moveBlock(idx, 1)}>Turun</Button>
							{#if editingId === b.id}
								<Button size="sm" variant="primary" loading={busy} onclick={() => saveEdit(b)}>Simpan</Button>
								<Button size="sm" variant="ghost" disabled={busy} onclick={cancelEdit}>Batal</Button>
							{:else}
								<Button size="sm" variant="secondary" disabled={busy} onclick={() => startEdit(b)}>Ubah</Button>
							{/if}
							<Button size="sm" variant="danger" disabled={busy} onclick={() => removeBlock(b)}>Hapus</Button>
						</div>
					</div>
					{#if editingId === b.id}
						<div class="mt-2 grid gap-2 rounded-lg border border-slate-200 bg-slate-50 p-2.5 sm:grid-cols-3">
							<select class={controlClass} bind:value={editType} aria-label="Jenis blok suntingan">
								{#each BLOCK_TYPES as opt (opt.value)}
									<option value={opt.value}>{opt.label}</option>
								{/each}
							</select>
							<input class={controlClass} placeholder="Judul blok" bind:value={editTitle} />
							<input class={controlClass} placeholder="Isi / URL singkat" bind:value={editText} />
							<textarea
								class="{controlMonoClass} sm:col-span-3"
								rows="3"
								placeholder="Properti JSON tambahan (opsional)"
								bind:value={editExtraJson}
							></textarea>
						</div>
					{:else}
						<pre class="mt-1 overflow-x-auto rounded bg-slate-50 p-2 font-mono text-[11px] text-slate-700">{JSON.stringify(b.content, null, 2)}</pre>
					{/if}
				</li>
			{/each}
		</ol>
	{/if}
</section>
