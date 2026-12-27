<script lang="ts">
// Content of one site page: add, edit, reorder, and delete its blocks.
import { untrack } from "svelte";
import { EmptyState, LoadingState } from "@edutren/ui";
import { session } from "#lib";
import { blockText } from "../../../public";
import type { Row } from "../../../shared/core/index";
import { controlClass, fieldLabelClass, fieldLabelTextClass } from "../../../shared/ui/form/control";
import { Banner, Button, confirmDialog, Dialog, StatusBadge } from "../../../shared/ui/index";

interface BlockItem {
	id: string;
	page_id: string;
	block_type: string;
	position: number;
	content: Record<string, unknown>;
}

const { row }: { code: string; viewKey: string; row: Row } = $props();

const BLOCK_TYPES = [
	{ value: "text", label: "Teks", hint: "" },
	{ value: "hero", label: "Pembuka", hint: "Kalimat pertama yang dibaca pengunjung." },
	{ value: "image", label: "Gambar", hint: "Tempel alamat gambar yang diawali https://. Baris lain menjadi keterangan." },
	{ value: "gallery", label: "Galeri", hint: "Satu alamat gambar per baris, diawali https://." },
	{ value: "stats", label: "Angka penting", hint: "Satu angka per baris, mis. 420 siswa." },
	{ value: "posts", label: "Pengantar berita", hint: "Daftar berita terbaru tampil otomatis di bawah halaman." },
	{ value: "cta", label: "Ajakan", hint: "Kalimat singkat, mis. cara mendaftar." },
];
const typeLabel = (type: string) => BLOCK_TYPES.find((t) => t.value === type)?.label ?? "Blok lain";
const titleText = (block: BlockItem) => (typeof block.content?.title === "string" ? block.content.title : "");

const pageId = $derived(String(row.id ?? ""));
const path = $derived(`/website/pages/${encodeURIComponent(pageId)}/blocks`);
let blocks = $state<BlockItem[]>([]);
let loading = $state(true);
let busy = $state(false);
let notice = $state<string | null>(null);
let error = $state<string | null>(null);
let form = $state<{ block: BlockItem | null; type: string; title: string; text: string } | null>(null);
let formError = $state<string | null>(null);
let loadSeq = 0;
const hint = $derived(BLOCK_TYPES.find((t) => t.value === form?.type)?.hint);

async function load() {
	if (!pageId) return;
	const seq = ++loadSeq;
	loading = blocks.length === 0;
	try {
		const res = await session.client.apiList<{ data?: BlockItem[] }>(path, "limit=100");
		if (seq === loadSeq) blocks = Array.isArray(res?.data) ? res.data : [];
	} catch (e) {
		if (seq === loadSeq) error = e instanceof Error ? e.message : "Isi halaman gagal dimuat.";
	} finally {
		if (seq === loadSeq) loading = false;
	}
}

function openForm(block: BlockItem | null) {
	formError = null;
	form = {
		block,
		type: block?.block_type ?? "text",
		title: block ? titleText(block) : "",
		text: block ? blockText(block.content ?? {}) : "",
	};
}

/** Closing by accident (Escape, a click outside) must not throw away typed text. */
async function requestClose() {
	if (!form || busy) return;
	const { block, type, title, text } = form;
	const changed = block
		? type !== block.block_type || title !== titleText(block) || text !== blockText(block.content ?? {})
		: Boolean(title.trim() || text.trim());
	if (
		changed &&
		!(await confirmDialog({
			title: "Buang isian?",
			message: "Data yang sudah Anda ketik belum disimpan.",
			confirmLabel: "Buang isian",
			cancelLabel: "Lanjut mengisi",
		}))
	)
		return;
	form = null;
}

/** Settings this form does not show stay in the block. */
function contentOf(block: BlockItem | null, title: string, text: string): Record<string, unknown> {
	const before = block?.content ?? {};
	if (block && text === blockText(before)) return { ...before, title };
	const kept = Object.entries(before).filter(
		([key, value]) => !(["body", "value", "content", "html"].includes(key) && typeof value === "string"),
	);
	return { ...Object.fromEntries(kept), title, text };
}

async function save() {
	if (!form || busy) return;
	const { block, type } = form;
	const title = form.title.trim();
	const text = form.text.trim();
	if (!title && !text) {
		formError = "Isi judul atau teksnya.";
		return;
	}
	busy = true;
	formError = null;
	try {
		await session.client.apiWrite(block ? `${path}/${encodeURIComponent(block.id)}` : path, {
			method: block ? "PATCH" : "POST",
			body: JSON.stringify({ block_type: type, content: contentOf(block, title, text) }),
		});
		notice = block ? "Blok diperbarui." : "Blok ditambahkan di akhir halaman.";
		form = null;
		await load();
	} catch (err) {
		formError = err instanceof Error ? err.message : "Blok gagal disimpan.";
	} finally {
		busy = false;
	}
}

async function run(work: () => Promise<unknown>, done: string, fallback: string) {
	busy = true;
	error = null;
	notice = null;
	try {
		await work();
		notice = done;
		await load();
	} catch (err) {
		error = err instanceof Error ? err.message : fallback;
	} finally {
		busy = false;
	}
}

async function removeBlock(block: BlockItem) {
	const name = titleText(block) || typeLabel(block.block_type);
	if (!(await confirmDialog({ title: `Hapus blok "${name}"?`, message: "Isi blok ini hilang dari halaman situs." }))) return;
	await run(
		() => session.client.apiWrite(`${path}/${encodeURIComponent(block.id)}`, { method: "DELETE" }),
		"Blok dihapus.",
		"Blok gagal dihapus.",
	);
}

async function moveBlock(index: number, delta: -1 | 1) {
	const next = [...blocks];
	const [item] = next.splice(index, 1);
	if (!item) return;
	next.splice(index + delta, 0, item);
	await run(
		() => session.client.apiWrite(`${path}/reorder`, { method: "POST", body: JSON.stringify({ block_ids: next.map((b) => b.id) }) }),
		"Urutan blok disimpan.",
		"Urutan blok gagal disimpan.",
	);
}

$effect(() => {
	void pageId;
	// load() reads `blocks` before it waits, so tracking it here would reload forever.
	untrack(() => {
		form = null;
		blocks = [];
		void load();
	});
});
</script>

<section class="space-y-4 rounded-xl border border-slate-200 bg-white p-4 sm:p-5">
	<div class="flex flex-wrap items-start justify-between gap-3">
		<div>
			<div class="flex flex-wrap items-center gap-2">
				<h2 class="text-base font-semibold text-slate-900">Isi halaman</h2>
				<StatusBadge value={String(row.status ?? "DRAFT")} />
			</div>
			<p class="mt-0.5 text-sm text-slate-600">Blok tampil di situs menurut urutan di bawah ini.</p>
		</div>
		<Button variant="primary" icon="plus" onclick={() => openForm(null)}>Tambah blok</Button>
	</div>

	{#if notice}<Banner tone="success" onDismiss={() => (notice = null)}>{notice}</Banner>{/if}
	{#if error}<Banner tone="danger" onDismiss={() => (error = null)}>{error}</Banner>{/if}

	{#if loading}
		<LoadingState label="Memuat isi halaman…" />
	{:else if blocks.length === 0}
		<EmptyState title="Halaman masih kosong" description="Tambahkan blok pertama, misalnya teks sambutan." />
	{:else}
		<ol class="divide-y divide-slate-200 rounded-lg border border-slate-200">
			{#each blocks as block, index (block.id)}
				<li class="flex flex-col gap-3 p-3 sm:flex-row sm:items-start sm:justify-between">
					<div class="min-w-0">
						<p class="text-xs text-slate-600">{index + 1}. {typeLabel(block.block_type)}</p>
						{#if titleText(block)}<p class="font-semibold break-words text-slate-900">{titleText(block)}</p>{/if}
						<p class="line-clamp-3 text-sm break-words whitespace-pre-line text-slate-700">{blockText(block.content ?? {})}</p>
					</div>
					<div class="flex shrink-0 flex-wrap gap-1.5">
						<Button variant="ghost" icon="chevron-up" label="Naikkan blok {index + 1}" disabled={busy || index === 0} onclick={() => void moveBlock(index, -1)} />
						<Button variant="ghost" icon="chevron-down" label="Turunkan blok {index + 1}" disabled={busy || index === blocks.length - 1} onclick={() => void moveBlock(index, 1)} />
						<Button icon="edit" disabled={busy} onclick={() => openForm(block)}>Ubah</Button>
						<Button variant="ghost" icon="trash" label="Hapus blok {index + 1}" disabled={busy} onclick={() => void removeBlock(block)} />
					</div>
				</li>
			{/each}
		</ol>
	{/if}
</section>

{#if form}
	<Dialog open title={form.block ? "Ubah blok" : "Tambah blok"} onClose={() => void requestClose()}>
		<form
			class="space-y-4"
			onsubmit={(event) => {
				event.preventDefault();
				void save();
			}}
		>
			{#if formError}<Banner tone="danger">{formError}</Banner>{/if}
			<label class={fieldLabelClass}>
				<span class={fieldLabelTextClass}>Jenis</span>
				<select class={controlClass} bind:value={form.type}>
					{#if !BLOCK_TYPES.some((t) => t.value === form?.type)}<option value={form.type}>{typeLabel(form.type)}</option>{/if}
					{#each BLOCK_TYPES as type (type.value)}<option value={type.value}>{type.label}</option>{/each}
				</select>
			</label>
			<label class={fieldLabelClass}>
				<span class={fieldLabelTextClass}>Judul (opsional)</span>
				<input class={controlClass} maxlength="160" bind:value={form.title} />
			</label>
			<div>
				<label class={fieldLabelClass}>
					<span class={fieldLabelTextClass}>Isi</span>
					<textarea class="{controlClass} py-2" rows="6" bind:value={form.text} aria-describedby="page-block-hint"></textarea>
				</label>
				<p id="page-block-hint" class="mt-1 text-xs text-slate-600">{hint}</p>
			</div>
		</form>
		{#snippet footer()}
			<Button onclick={() => void requestClose()} disabled={busy}>Batal</Button>
			<Button variant="primary" loading={busy} onclick={() => void save()}>Simpan</Button>
		{/snippet}
	</Dialog>
{/if}
