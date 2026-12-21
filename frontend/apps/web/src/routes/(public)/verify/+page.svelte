<script lang="ts">
import { goto } from "$app/navigation";
import Icon from "../../../lib/shared/ui/Icon.svelte";

// The document code from the QR is a UUID; QR links go straight to /verify/{id}.
let code = $state("");
let invalid = $state(false);
const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;

function submit(event: SubmitEvent) {
	event.preventDefault();
	const id = code.trim();
	invalid = !UUID.test(id);
	if (!invalid) goto(`/verify/${id.toLowerCase()}`);
}
</script>

<svelte:head>
	<title>Verifikasi Dokumen</title>
</svelte:head>

<section class="mx-auto max-w-2xl px-4 py-12">
	<span class="grid size-11 place-items-center rounded-lg bg-teal-50 text-teal-800"><Icon name="shield-check" size={22} /></span>
	<h1 class="mt-4 text-2xl font-semibold tracking-tight text-slate-900">Verifikasi dokumen</h1>
	<p class="mt-2 text-sm leading-relaxed text-slate-600">
		Pindai kode QR pada dokumen, atau masukkan kode dokumen yang tercetak di bawah QR untuk memastikan dokumen asli dan belum dicabut.
	</p>
	<form class="mt-6 flex flex-col gap-2 sm:flex-row" onsubmit={submit}>
		<label class="sr-only" for="doc-code">Kode dokumen</label>
		<input
			id="doc-code"
			class="min-w-0 flex-1 rounded-md border border-slate-300 px-3 py-2 font-mono text-sm focus:border-teal-600 focus:outline-none"
			placeholder="contoh: 0190f5c2-…"
			bind:value={code}
			aria-invalid={invalid}
			aria-describedby={invalid ? "doc-code-error" : undefined}
			autocomplete="off"
		/>
		<button type="submit" class="rounded-md bg-teal-700 px-4 py-2 text-sm font-medium text-white hover:bg-teal-800">
			Periksa
		</button>
	</form>
	{#if invalid}
		<p id="doc-code-error" class="mt-2 text-sm text-red-700">Kode dokumen tidak dikenali. Periksa kembali 36 karakter kodenya.</p>
	{/if}
</section>
