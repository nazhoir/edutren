<script lang="ts">
	// Kartu Berkas Pribadi per orang (NIK): Foto, KTP, Kartu Keluarga, Akta Kelahiran, Ijazah.
	// Terhubung langsung ke `/api/v1/persons/{personId}/documents`.
	import { onMount } from "svelte";
	import Banner from "../demo/ui/Banner.svelte";
	import Button from "../demo/ui/Button.svelte";
	import Dialog from "../demo/ui/Dialog.svelte";
	import Icon from "../demo/ui/Icon.svelte";
	import StatusBadge from "../demo/ui/StatusBadge.svelte";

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
		onPhotoChange?: (dataUrl: string | null) => void;
	}

	const { personId, canVerify = false, onPhotoChange }: Props = $props();

	const SLOTS: { kind: string; label: string; hint: string; accept: string }[] = [
		{ kind: "PHOTO", label: "Foto pengguna", hint: "JPG/PNG maks. 1 MB · menjadi foto profil", accept: "image/*" },
		{ kind: "KTP", label: "KTP", hint: "JPG/PNG/PDF maks. 1,5 MB", accept: "image/*,application/pdf" },
		{ kind: "KK", label: "Kartu Keluarga", hint: "JPG/PNG/PDF maks. 1,5 MB", accept: "image/*,application/pdf" },
		{ kind: "AKTA_LAHIR", label: "Akta Kelahiran", hint: "JPG/PNG/PDF maks. 1,5 MB", accept: "image/*,application/pdf" },
		{ kind: "IJAZAH", label: "Ijazah terakhir", hint: "JPG/PNG/PDF maks. 1,5 MB", accept: "image/*,application/pdf" },
	];

	let docs = $state<PersonDocumentDto[]>([]);
	let loading = $state(true);
	let busyKind = $state<string | null>(null);
	let error = $state<string | null>(null);
	let notice = $state<string | null>(null);
	let previewDoc = $state<PersonDocumentDto | null>(null);
	let rejectDoc = $state<PersonDocumentDto | null>(null);
	let rejectNote = $state("");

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
			const res = await fetch(`/api/v1/persons/${encodeURIComponent(personId)}/documents`, {
				credentials: "same-origin",
			});
			const json = await res.json().catch(() => ({}));
			if (!res.ok) throw new Error(json?.error?.message ?? "Gagal memuat berkas pribadi.");
			docs = json.data ?? [];
			const photo = docs.find((d) => d.kind === "PHOTO");
			onPhotoChange?.(photo?.file_key.startsWith("data:image/") ? photo.file_key : null);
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
			const res = await fetch(`/api/v1/persons/${encodeURIComponent(personId)}/documents`, {
				method: "POST",
				credentials: "same-origin",
				headers: { "content-type": "application/json" },
				body: JSON.stringify({
					kind,
					file_key: dataUrl,
					file_name: file.name,
					mime_type: file.type || "application/octet-stream",
					size_bytes: file.size,
				}),
			});
			const json = await res.json().catch(() => ({}));
			if (!res.ok) throw new Error(json?.error?.message ?? "Gagal mengunggah berkas.");
			notice = "Berkas berhasil diunggah dan menunggu verifikasi.";
			await load();
		} catch (e) {
			error = e instanceof Error ? e.message : "Gagal mengunggah berkas.";
		} finally {
			busyKind = null;
		}
	}

	async function verify(doc: PersonDocumentDto, status: "VERIFIED" | "REJECTED", note?: string) {
		busyKind = doc.kind;
		error = null;
		notice = null;
		try {
			const res = await fetch(
				`/api/v1/persons/${encodeURIComponent(personId)}/documents/${encodeURIComponent(doc.id)}/verify`,
				{
					method: "PATCH",
					credentials: "same-origin",
					headers: { "content-type": "application/json" },
					body: JSON.stringify({ status, note: note?.trim() || null }),
				},
			);
			const json = await res.json().catch(() => ({}));
			if (!res.ok) throw new Error(json?.error?.message ?? "Gagal memverifikasi berkas.");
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
			const res = await fetch(
				`/api/v1/persons/${encodeURIComponent(personId)}/documents/${encodeURIComponent(doc.id)}`,
				{ method: "DELETE", credentials: "same-origin" },
			);
			const json = await res.json().catch(() => ({}));
			if (!res.ok) throw new Error(json?.error?.message ?? "Gagal menghapus berkas.");
			notice = "Berkas dihapus.";
			await load();
		} catch (e) {
			error = e instanceof Error ? e.message : "Gagal menghapus berkas.";
		} finally {
			busyKind = null;
		}
	}

	$effect(() => {
		if (personId) void load();
	});

	onMount(() => {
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
			{docs.length} / {SLOTS.length} terunggah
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
			{#each SLOTS as slot (slot.kind)}
				{@const doc = docOf(slot.kind)}
				{@const inputId = `doc-upload-${personId}-${slot.kind}`}
				<li class="flex flex-wrap items-center justify-between gap-3 py-3">
					<div class="flex min-w-0 items-center gap-3">
						{#if slot.kind === "PHOTO" && doc?.file_key.startsWith("data:image/")}
							<img src={doc.file_key} alt="Foto pengguna" width="40" height="40" class="size-10 rounded-full border border-slate-200 object-cover" />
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
										· {doc.status === "REJECTED" ? "Ditolak" : "Diverifikasi"} {new Date(doc.verified_at).toLocaleDateString("id-ID")}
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
						<input id={inputId} type="file" accept={slot.accept} class="sr-only" onchange={(e) => void handleFileSelect(slot.kind, e)} />
						<label
							for={inputId}
							class="inline-flex min-h-9 cursor-pointer items-center gap-1.5 rounded-md border border-slate-300 bg-white px-3 text-xs font-medium text-slate-800 hover:bg-slate-50"
						>
							<Icon name="upload" size={14} />
							{busyKind === slot.kind ? "Mengunggah…" : doc ? "Ganti" : "Unggah"}
						</label>
					</div>
				</li>
			{/each}
		</ul>
	{/if}
</section>

<Dialog open={!!previewDoc} title={previewDoc?.file_name ?? "Pratinjau berkas"} onClose={() => (previewDoc = null)}>
	{#if previewDoc}
		{#if previewDoc.file_key.startsWith("data:image/")}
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
