<script lang="ts">
	// Berkas pribadi: foto, KTP, Kartu Keluarga, Akta Kelahiran, Ijazah — unggah, pratinjau,
	// verifikasi berjenjang. Tabel & endpoint unggah belum ada di backend (target demo).
	import { dateId, fileName } from "../core/format";
	import type { Row } from "../core/types";
	import { db } from "../data/db.svelte";
	import { demo } from "../state/demo.svelte";
	import { perform } from "../state/query.svelte";
	import Button from "../ui/Button.svelte";
	import Dialog from "../ui/Dialog.svelte";
	import FileInput from "../ui/form/FileInput.svelte";
	import Icon from "../ui/Icon.svelte";
	import StatusBadge from "../ui/StatusBadge.svelte";

	interface Props {
		personId: string;
		title?: string;
	}

	const { personId, title = "Berkas pribadi" }: Props = $props();

	interface Kind {
		kind: string;
		label: string;
		accept: string;
		maxBytes: number;
		readAsDataUrl?: boolean;
	}

	const KINDS: Kind[] = [
		{ kind: "PHOTO", label: "Foto pengguna", accept: "image/jpeg,image/png", maxBytes: 2 * 1024 * 1024, readAsDataUrl: true },
		{ kind: "KTP", label: "KTP", accept: "image/*,application/pdf", maxBytes: 5 * 1024 * 1024 },
		{ kind: "KK", label: "Kartu Keluarga", accept: "image/*,application/pdf", maxBytes: 5 * 1024 * 1024 },
		{ kind: "AKTA_LAHIR", label: "Akta Kelahiran", accept: "image/*,application/pdf", maxBytes: 5 * 1024 * 1024 },
		{ kind: "IJAZAH", label: "Ijazah terakhir", accept: "image/*,application/pdf", maxBytes: 5 * 1024 * 1024 },
	];

	const docs = $derived(db.where("core_person_documents", (d) => d.person_id === personId));
	const canWrite = $derived(demo.can("ACADEMIC_WRITE") || demo.can("MANAGE"));
	const canVerify = $derived(demo.can("APPROVE"));
	let preview = $state<{ doc: Row; label: string } | null>(null);

	// Salinan: baris diperbarui di tempat, jadi referensi yang sama tidak memicu render ulang.
	function docOf(kind: string): Row | undefined {
		const doc = docs.find((d) => d.kind === kind);
		return doc ? { ...doc } : undefined;
	}

	function audit(action: string, doc: Row, detail?: string): void {
		db.insert("core_audit_logs", { user_id: db.persona.adminUserId, module_code: "core", action, entity: "core_person_documents", entity_id: doc.id, detail: detail ?? null, ip_address: "10.10.0.15" });
	}

	async function save(kind: Kind, key: string | null) {
		const current = docOf(kind.kind);
		if (!key) {
			if (!current) return;
			await perform(
				() => {
					db.remove("core_person_documents", current.id);
					audit("PERSON_DOCUMENT_DELETED", current, kind.label);
				},
				{ success: `${kind.label} dihapus.` },
			);
			return;
		}
		await perform(
			() => {
				const patch = { file_key: key, file_name: fileName(key), status: "PENDING", verified_by: null, verified_at: null, note: null };
				if (current) {
					db.update("core_person_documents", current.id, patch);
					audit("PERSON_DOCUMENT_REPLACED", current, kind.label);
				} else {
					const doc = db.insert("core_person_documents", { person_id: personId, kind: kind.kind, ...patch });
					audit("PERSON_DOCUMENT_UPLOADED", doc, kind.label);
				}
			},
			{ success: `${kind.label} diunggah; menunggu verifikasi.` },
		);
	}

	async function decide(doc: Row, status: "VERIFIED" | "REJECTED") {
		await perform(
			() => {
				db.update("core_person_documents", doc.id, { status, verified_by: db.persona.adminUserId, verified_at: new Date().toISOString(), note: status === "REJECTED" ? "Berkas tidak jelas/terbaca; unggah ulang." : null });
				audit(status === "VERIFIED" ? "PERSON_DOCUMENT_VERIFIED" : "PERSON_DOCUMENT_REJECTED", doc, status);
				if (status === "REJECTED") db.insert("core_notifications", { audience: "admin", kind: "WARNING", title: `Berkas ${String(doc.file_name ?? "")} ditolak`, body: "Unggah ulang berkas yang jelas.", link: "/demo/admin/users", role_code: "STAFF", read_at: null });
			},
			{ success: status === "VERIFIED" ? "Berkas diverifikasi." : "Berkas ditolak; pengguna diminta unggah ulang." },
		);
	}
</script>

<section class="rounded-lg border border-slate-200 bg-white p-4" aria-labelledby="docs-title">
	<div class="flex flex-wrap items-start justify-between gap-2">
		<div>
			<h3 id="docs-title" class="text-sm font-semibold">{title}</h3>
			<p class="mt-0.5 text-xs text-slate-500">Foto, KTP, KK, akta kelahiran, dan ijazah tersimpan pada satu orang (NIK), bukan per akun.</p>
		</div>
		{#if demo.showTargets}<span class="rounded bg-violet-100 px-1.5 py-0.5 text-[10px] font-semibold text-violet-800 uppercase">target</span>{/if}
	</div>
	<div class="mt-3 grid gap-3 sm:grid-cols-2">
		{#each KINDS as k (k.kind)}
			{@const doc = docOf(k.kind)}
			<div class="flex flex-col gap-2 rounded-md border border-slate-200 p-3" data-kind={k.kind}>
				<div class="flex items-start justify-between gap-2">
					<div class="flex min-w-0 items-center gap-2">
						{#if k.kind === "PHOTO" && doc && String(doc.file_key).startsWith("data:")}
							<img src={String(doc.file_key)} alt="Foto {personId}" class="size-10 shrink-0 rounded-full object-cover" />
						{:else}
							<span class="grid size-9 shrink-0 place-items-center rounded-full bg-slate-100 text-slate-600"><Icon name={k.kind === "PHOTO" ? "camera" : "file"} size={16} /></span>
						{/if}
						<p class="truncate text-sm font-medium">{k.label}</p>
					</div>
					{#if doc}<StatusBadge value={doc.status} />{/if}
				</div>
				{#if doc}
					<p class="truncate text-xs text-slate-600" title={String(doc.file_name ?? doc.file_key)}>{String(doc.file_name ?? doc.file_key)}</p>
					<p class="text-xs text-slate-500">
						{#if doc.verified_at}{doc.status === "REJECTED" ? "Ditolak" : "Diverifikasi"} {dateId(doc.verified_at)}{:else if doc.created_at}Diunggah {dateId(doc.created_at)}{/if}
					</p>
					{#if doc.note}<p class="text-xs text-rose-700">{doc.note}</p>{/if}
					<div class="flex flex-wrap gap-1">
						<Button size="sm" variant="ghost" icon="eye" onclick={() => (preview = { doc, label: k.label })}>Pratinjau</Button>
						{#if canVerify && doc.status === "PENDING"}
							<Button size="sm" variant="ghost" icon="check" onclick={() => decide(doc, "VERIFIED")}>Verifikasi</Button>
							<Button size="sm" variant="ghost" icon="x" onclick={() => decide(doc, "REJECTED")}>Tolak</Button>
						{/if}
					</div>
				{:else}
					<p class="text-xs text-slate-500">Belum ada berkas.</p>
				{/if}
				<FileInput id={`doc-${personId}-${k.kind}`} value={doc?.file_key ?? null} onChange={(key) => save(k, key)} accept={k.accept} maxBytes={k.maxBytes} readAsDataUrl={k.readAsDataUrl ?? false} disabled={!canWrite} />
			</div>
		{/each}
	</div>
	{#if !canWrite}<p class="mt-2 text-xs text-slate-500">Hanya peran dengan izin tulis akademik/admin yang dapat mengunggah berkas.</p>{/if}
</section>

<Dialog open={!!preview} title={preview ? `Pratinjau ${preview.label}` : "Pratinjau"} description={preview ? String(preview.doc.file_name ?? "") : undefined} onClose={() => (preview = null)}>
	{#if preview}
		{#if String(preview.doc.file_key).startsWith("data:")}
			<img src={String(preview.doc.file_key)} alt={`Pratinjau ${preview.label}`} class="mx-auto max-h-[60svh] rounded-md" />
		{:else}
			<div class="rounded-md border border-dashed border-slate-300 bg-slate-50 p-6 text-center text-sm text-slate-600">
				<p class="font-medium text-slate-800">{fileName(preview.doc.file_key)}</p>
				<p class="mt-1 text-xs">Pratinjau dokumen (PDF/gambar) memerlukan endpoint berkas di backend; demo hanya menyimpan nama berkas.</p>
			</div>
		{/if}
		<dl class="mt-3 grid grid-cols-2 gap-2 text-xs">
			<div><dt class="text-slate-500">Jenis</dt><dd class="font-medium">{preview.label}</dd></div>
			<div><dt class="text-slate-500">Status</dt><dd class="font-medium">{preview.doc.status}</dd></div>
		</dl>
	{/if}
</Dialog>
