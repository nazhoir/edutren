<script lang="ts">
import type { VerifyResult } from "../../../../../lib/public";
import { dateTimeShortId } from "../../../../../lib/shared/core/format";
import Icon from "../../../../../lib/shared/ui/Icon.svelte";

const { data } = $props();

const MAX_BYTES = 2 * 1024 * 1024;
let check = $state<VerifyResult | null>(null);
let checking = $state(false);
let checkError = $state<string | null>(null);
let fileName = $state<string | null>(null);

const doc = $derived(check ?? data.doc);
const verdict = $derived.by(() => {
	if (doc.verdict === "DICABUT")
		return {
			tone: "red",
			icon: "x-circle",
			title: "Dokumen sudah dicabut",
			body: "Penerbit telah mencabut dokumen ini. Dokumen tidak berlaku lagi.",
		};
	if (doc.verdict === "BERKAS_TIDAK_COCOK")
		return {
			tone: "red",
			icon: "alert",
			title: "Berkas tidak cocok dengan segel",
			body: "Berkas yang diunggah berbeda dari dokumen asli yang ditandatangani.",
		};
	return {
		tone: "green",
		icon: "shield-check",
		title: "Dokumen sah dan tersegel",
		body: "Surat resmi ini terdaftar, ditandatangani secara elektronik, dan masih berlaku.",
	};
});

const toneClass: Record<string, string> = {
	green: "border-emerald-200 bg-emerald-50 text-emerald-900",
	red: "border-red-200 bg-red-50 text-red-900",
};

const apiBase = (import.meta.env?.PUBLIC_API_BASE_URL || "/api/v1").replace(
	/\/$/,
	"",
);

async function checkFile(event: Event) {
	const input = event.currentTarget as HTMLInputElement;
	const file = input.files?.[0];
	if (!file) return;
	fileName = file.name;
	checkError = null;
	if (file.size > MAX_BYTES) {
		checkError = "Berkas lebih dari 2 MB. Unggah PDF hasil unduhan resmi.";
		return;
	}
	checking = true;
	try {
		const res = await fetch(
			`${apiBase}/public/verify/token/${encodeURIComponent(data.token)}/check-file`,
			{
				method: "POST",
				headers: { "content-type": "application/octet-stream" },
				body: file,
			},
		);
		if (!res.ok) throw new Error("fail");
		const json = (await res.json()) as { data: VerifyResult };
		check = json.data;
	} catch {
		checkError = "Berkas belum dapat diperiksa. Coba lagi beberapa saat.";
	} finally {
		checking = false;
		input.value = "";
	}
}
</script>

<svelte:head>
	<title>Verifikasi Surat · {doc.letter_number ?? doc.title}</title>
	<meta name="robots" content="noindex" />
</svelte:head>

<section class="mx-auto max-w-3xl px-4 py-10">
	<a href="/verify" class="text-sm font-medium text-teal-800 hover:text-teal-900">&larr; Verifikasi dokumen lain</a>

	<div class="mt-4 flex gap-3 rounded-xl border p-5 {toneClass[verdict.tone]}" role="status">
		<Icon name={verdict.icon} size={24} class="shrink-0" />
		<div>
			<h1 class="text-lg font-semibold">{verdict.title}</h1>
			<p class="mt-1 text-sm">{verdict.body}</p>
		</div>
	</div>

	<dl class="mt-6 grid gap-x-6 gap-y-4 rounded-xl border border-slate-200 bg-white p-5 text-sm sm:grid-cols-2">
		{#if doc.letter_number}
			<div>
				<dt class="text-slate-500">Nomor surat</dt>
				<dd class="mt-0.5 font-medium text-slate-900">{doc.letter_number}</dd>
			</div>
		{/if}
		{#if doc.category}
			<div>
				<dt class="text-slate-500">Jenis / klasifikasi</dt>
				<dd class="mt-0.5 text-slate-900">{doc.category}</dd>
			</div>
		{/if}
		<div class="sm:col-span-2">
			<dt class="text-slate-500">Perihal / judul</dt>
			<dd class="mt-0.5 font-medium text-slate-900">{doc.subject ?? doc.title}</dd>
		</div>
		{#if doc.issuer_name}
			<div>
				<dt class="text-slate-500">Penerbit</dt>
				<dd class="mt-0.5 text-slate-900">{doc.issuer_name}</dd>
			</div>
		{/if}
		{#if doc.letter_date}
			<div>
				<dt class="text-slate-500">Tanggal surat</dt>
				<dd class="mt-0.5 text-slate-900">{doc.letter_date}</dd>
			</div>
		{/if}
		{#if doc.signer_names && doc.signer_names.length}
			<div class="sm:col-span-2">
				<dt class="text-slate-500">Penandatangan</dt>
				<dd class="mt-0.5 text-slate-900">{doc.signer_names.join(", ")}</dd>
			</div>
		{/if}
		<div>
			<dt class="text-slate-500">Status keaslian</dt>
			<dd class="mt-0.5 font-medium text-slate-900">{doc.status === "SEALED" ? "Asli & Tersegel" : "Dicabut"}</dd>
		</div>
		<div>
			<dt class="text-slate-500">Disegel pada</dt>
			<dd class="mt-0.5 text-slate-900">{dateTimeShortId(doc.signed_at)}</dd>
		</div>
		{#if doc.revoked_at}
			<div class="sm:col-span-2">
				<dt class="text-slate-500">Dicabut pada</dt>
				<dd class="mt-0.5 text-slate-900">{dateTimeShortId(doc.revoked_at)}</dd>
			</div>
		{/if}
	</dl>

	<div class="mt-6 rounded-xl border border-slate-200 bg-white p-5">
		<h2 class="font-semibold text-slate-900">Cocokkan berkas PDF</h2>
		<p class="mt-1 text-sm text-slate-600">
			Unggah PDF yang Anda terima untuk memastikan isinya identik dengan dokumen asli. Berkas tidak disimpan.
		</p>
		<label
			class="mt-4 inline-flex min-h-11 cursor-pointer items-center gap-2 rounded-md border border-slate-300 px-4 py-2 text-sm font-medium text-slate-800 hover:bg-slate-50"
		>
			<Icon name="upload" size={16} />
			{checking ? "Memeriksa..." : "Pilih berkas PDF"}
			<input type="file" accept="application/pdf" class="sr-only" disabled={checking} onchange={checkFile} />
		</label>
		{#if fileName && check && !checking}
			<p class="mt-3 text-sm {check.file_matches_seal ? 'text-emerald-800' : 'text-red-700'}">
				{check.file_matches_seal
					? `"${fileName}" identik dengan dokumen yang ditandatangani.`
					: `"${fileName}" tidak identik dengan dokumen yang ditandatangani.`}
			</p>
		{/if}
		{#if checkError}
			<p class="mt-3 text-sm text-red-700" role="alert">{checkError}</p>
		{/if}
	</div>
</section>
