<script lang="ts">
// Personal files card per person (NIK): KTP, Family Card, Birth Certificate, Diploma.
// The profile photo is changed at the
// avatar (`people/ProfilePhoto.svelte`); here it is only reviewed.
import { onMount } from "svelte";
import { session } from "#lib";
import { dateId } from "../../shared/core/format";
import { photoOf, reloadPhoto } from "../people/photos.svelte";
import { Banner, Button, Dialog, Icon, StatusBadge } from "../../shared/ui/index";

export interface PersonDocumentDto {
	id: string;
	person_id: string;
	kind: string;
	file_key: string;
	file_name: string;
	mime_type: string;
	size_bytes: number;
	status: string;
	verified_by: string | null;
	verified_at: string | null;
	note: string | null;
	created_at: string;
}

interface Props {
	personId: string;
	canVerify?: boolean;
}

const { personId, canVerify = false }: Props = $props();

const SLOTS: { kind: string; label: string; hint: string; accept: string }[] = [
	{
		kind: "PHOTO",
		label: "Foto profil",
		hint: "",
		accept: "",
	},
	{
		kind: "KTP",
		label: "KTP",
		hint: "JPG/PNG/PDF maks. 1,5 MB · disimpan privat",
		accept: "image/jpeg,image/png,image/webp,application/pdf",
	},
	{
		kind: "KK",
		label: "Kartu Keluarga",
		hint: "JPG/PNG/PDF maks. 1,5 MB · disimpan privat",
		accept: "image/jpeg,image/png,image/webp,application/pdf",
	},
	{
		kind: "AKTA_LAHIR",
		label: "Akta Kelahiran",
		hint: "JPG/PNG/PDF maks. 1,5 MB · disimpan privat",
		accept: "image/jpeg,image/png,image/webp,application/pdf",
	},
	{
		kind: "IJAZAH",
		label: "Ijazah terakhir",
		hint: "JPG/PNG/PDF maks. 1,5 MB · disimpan privat",
		accept: "image/jpeg,image/png,image/webp,application/pdf",
	},
];

const photo = $derived(photoOf(personId));
let docs = $state<PersonDocumentDto[]>([]);
let loading = $state(true);
let busyKind = $state<string | null>(null);
let error = $state<string | null>(null);
let notice = $state<string | null>(null);
let previewDoc = $state<PersonDocumentDto | null>(null);
let rejectDoc = $state<PersonDocumentDto | null>(null);
let rejectNote = $state("");

/** The photo is only listed once there is one to review. */
const slots = $derived(
	SLOTS.filter((slot) => slot.kind !== "PHOTO" || docs.some((doc) => doc.kind === "PHOTO")),
);

function docOf(kind: string): PersonDocumentDto | undefined {
	const found = docs.find((d) => d.kind === kind);
	return found ? { ...found } : undefined;
}

function formatSize(bytes: number): string {
	if (bytes < 1024) return `${bytes} B`;
	if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
	return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

async function load() {
	if (!personId) return;
	loading = true;
	error = null;
	try {
		docs = await session.client.personDocuments(personId);
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal memuat berkas pribadi.";
	} finally {
		loading = false;
	}
}

function readDataUrl(file: File): Promise<string> {
	return new Promise((resolve, reject) => {
		const reader = new FileReader();
		reader.onload = () => resolve(String(reader.result ?? ""));
		reader.onerror = () => reject(new Error("Gagal membaca berkas."));
		reader.readAsDataURL(file);
	});
}

async function openPrivateFile(doc: PersonDocumentDto) {
	const fileId = doc.file_key.slice("file:".length);
	error = null;
	try {
		const link = await session.client.privateFileLink(fileId);
		window.open(link.url, "_blank", "noopener,noreferrer");
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal membuat tautan unduh.";
	}
}

async function handleFileSelect(kind: string, event: Event) {
	const input = event.currentTarget as HTMLInputElement;
	const file = input.files?.[0];
	input.value = "";
	if (!file) return;
	if (file.size > 1_500_000) {
		error = "Ukuran berkas melebihi batas 1,5 MB.";
		return;
	}
	busyKind = kind;
	error = null;
	notice = null;
	try {
		const dataUrl = await readDataUrl(file);
		const mimeType = file.type || "application/octet-stream";
		// F1.06: identity documents are stored as private files.
		const stored = await session.client.uploadPrivateFile({
			purpose: "PERSON_DOCUMENT",
			file_name: file.name,
			mime_type: mimeType,
			content_base64: dataUrl,
		});
		await session.client.uploadPersonDocument(personId, {
			kind,
			file_key: `file:${stored.id}`,
			file_name: file.name,
			mime_type: mimeType,
			size_bytes: file.size,
		});
		notice = "Berkas berhasil diunggah dan menunggu verifikasi.";
		await load();
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal mengunggah berkas.";
	} finally {
		busyKind = null;
	}
}

async function verify(
	doc: PersonDocumentDto,
	status: "VERIFIED" | "REJECTED",
	note?: string,
) {
	busyKind = doc.kind;
	error = null;
	notice = null;
	try {
		await session.client.verifyPersonDocument(personId, doc.id, {
			status,
			note: note?.trim() || null,
		});
		if (doc.kind === "PHOTO") reloadPhoto(personId);
		notice = status === "VERIFIED" ? "Berkas diverifikasi." : "Berkas ditolak.";
		rejectDoc = null;
		rejectNote = "";
		await load();
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal memverifikasi berkas.";
	} finally {
		busyKind = null;
	}
}

async function remove(doc: PersonDocumentDto) {
	busyKind = doc.kind;
	error = null;
	notice = null;
	try {
		await session.client.deletePersonDocument(personId, doc.id);
		if (doc.kind === "PHOTO") reloadPhoto(personId);
		notice = "Berkas dihapus.";
		await load();
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal menghapus berkas.";
	} finally {
		busyKind = null;
	}
}

// Also when the photo was changed at the avatar of the same page.
$effect(() => {
	void photo;
	if (personId) void load();
});
</script>

<section class="rounded-lg border border-slate-200 bg-white p-4">
	<div class="flex flex-wrap items-center justify-between gap-2">
		<div>
			<h2 class="text-sm font-semibold text-slate-900">Berkas pribadi (berdasarkan NIK)</h2>
			<p class="text-xs text-slate-500">Satu berkas per jenis untuk satu orang di seluruh lembaga.</p>
		</div>
		<span class="rounded-full bg-slate-100 px-2.5 py-0.5 text-xs font-medium text-slate-700">
			{docs.length} / {slots.length} terunggah
		</span>
	</div>

	{#if notice}
		<div class="mt-3"><Banner tone="success">{notice}</Banner></div>
	{/if}
	{#if error}
		<div class="mt-3"><Banner tone="danger">{error}</Banner></div>
	{/if}

	{#if loading}
		<p class="mt-4 text-sm text-slate-500">Memuat berkas pribadi…</p>
	{:else}
		<ul class="mt-3 divide-y divide-slate-100">
			{#each slots as slot (slot.kind)}
				{@const doc = docOf(slot.kind)}
				{@const inputId = `doc-upload-${personId}-${slot.kind}`}
				<li class="flex flex-wrap items-center justify-between gap-3 py-3">
					<div class="flex min-w-0 items-center gap-3">
						{#if slot.kind === "PHOTO" && photo}
							<img src={photo} alt="Foto profil" width="40" height="40" class="size-10 rounded-full border border-slate-200 object-cover" />
						{:else}
							<span class="grid size-10 shrink-0 place-items-center rounded-lg {doc ? 'bg-teal-50 text-teal-800' : 'bg-slate-100 text-slate-500'}">
								<Icon name={slot.kind === "PHOTO" ? "camera" : "file-text"} size={18} />
							</span>
						{/if}
						<div class="min-w-0">
							<p class="text-sm font-medium text-slate-900">{slot.label}</p>
							{#if doc}
								<p class="truncate text-xs text-slate-600">
									{doc.file_name} · {formatSize(doc.size_bytes)}
									{#if doc.verified_at}
										· {doc.status === "REJECTED" ? "Ditolak" : "Diverifikasi"} {dateId(doc.verified_at)}
									{/if}
								</p>
								{#if doc.note}
									<p class="text-xs text-rose-700">Catatan: {doc.note}</p>
								{/if}
							{:else}
								<p class="text-xs text-slate-500">{slot.hint}</p>
							{/if}
						</div>
					</div>

					<div class="flex flex-wrap items-center gap-1.5">
						{#if doc}
							<StatusBadge value={doc.status} />
							<Button size="sm" variant="ghost" icon="eye" onclick={() => (previewDoc = doc)}>Lihat</Button>
							{#if canVerify && doc.status !== "VERIFIED"}
								<Button size="sm" variant="primary" icon="check" loading={busyKind === slot.kind} onclick={() => void verify(doc, "VERIFIED")}>Verifikasi</Button>
							{/if}
							{#if canVerify && doc.status !== "REJECTED"}
								<Button size="sm" variant="danger" onclick={() => { rejectDoc = doc; rejectNote = doc.note ?? ""; }}>Tolak</Button>
							{/if}
							<Button size="sm" variant="ghost" icon="trash" label="Hapus {slot.label}" loading={busyKind === slot.kind} onclick={() => void remove(doc)} />
						{/if}
						{#if slot.kind !== "PHOTO"}
							<input id={inputId} type="file" accept={slot.accept} class="sr-only" onchange={(e) => void handleFileSelect(slot.kind, e)} />
							<label
								for={inputId}
								class="inline-flex min-h-9 cursor-pointer items-center gap-1.5 rounded-md border border-slate-300 bg-white px-3 text-xs font-medium text-slate-800 hover:bg-slate-50"
							>
								<Icon name="upload" size={14} />
								{busyKind === slot.kind ? "Mengunggah…" : doc ? "Ganti" : "Unggah"}
							</label>
						{/if}
					</div>
				</li>
			{/each}
		</ul>
	{/if}
</section>

<Dialog open={!!previewDoc} title={previewDoc?.file_name ?? "Pratinjau berkas"} onClose={() => (previewDoc = null)}>
	{#if previewDoc}
		{#if previewDoc.kind === "PHOTO" && photo}
			<img src={photo} alt="Foto profil" width="480" height="480" class="mx-auto max-h-96 rounded-lg border border-slate-200 object-contain" />
		{:else if previewDoc.file_key.startsWith("data:image/")}
			<img src={previewDoc.file_key} alt={previewDoc.file_name} width="480" height="360" class="mx-auto max-h-96 rounded-lg border border-slate-200 object-contain" />
		{:else}
			<div class="rounded-lg bg-slate-50 p-4 text-sm text-slate-700">
				<p class="font-medium">{previewDoc.file_name}</p>
				<p class="mt-1 text-xs text-slate-500">{previewDoc.mime_type} · {formatSize(previewDoc.size_bytes)}</p>
				{#if previewDoc.file_key.startsWith("data:")}
					<a href={previewDoc.file_key} download={previewDoc.file_name} class="mt-3 inline-flex items-center gap-1.5 text-sm font-medium text-teal-800 hover:underline">
						<Icon name="download" size={15} /> Unduh berkas
					</a>
				{/if}
				{#if previewDoc.file_key.startsWith("file:")}
					{@const doc = previewDoc}
					<div class="mt-3">
						<Button size="sm" icon="download" onclick={() => void openPrivateFile(doc)}>Unduh berkas</Button>
					</div>
					<p class="mt-2 text-xs text-slate-500">Tautan unduh berlaku 10 menit dan tercatat di log audit.</p>
				{/if}
			</div>
		{/if}
	{/if}
</Dialog>

<Dialog open={!!rejectDoc} title="Tolak berkas" size="sm" onClose={() => (rejectDoc = null)}>
	<label class="block text-sm">
		<span class="mb-1 block font-medium">Alasan penolakan</span>
		<textarea bind:value={rejectNote} rows="3" placeholder="Mis. foto buram atau NIK tidak terbaca" class="w-full rounded-md border border-slate-300 px-3 py-2 text-sm"></textarea>
	</label>
	{#snippet footer()}
		<Button onclick={() => (rejectDoc = null)}>Batal</Button>
		<Button variant="danger" onclick={() => rejectDoc && void verify(rejectDoc, "REJECTED", rejectNote)}>Simpan penolakan</Button>
	{/snippet}
</Dialog>
