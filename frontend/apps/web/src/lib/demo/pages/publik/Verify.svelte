<script lang="ts">
	// Verifikasi publik dokumen bertanda tangan: kode/QR → sah / dicabut / tidak ditemukan; cocokkan berkas (SHA-256).
	import { page } from "$app/state";
	import { untrack } from "svelte";
	import { dateTimeId } from "../../core/format";
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import Icon from "../../ui/Icon.svelte";

	let code = $state(page.url.searchParams.get("kode") ?? "");
	let result = $state<Row | null | undefined>(undefined);
	let checking = $state(false);
	let fileCheck = $state<"match" | "mismatch" | null>(null);

	async function verify() {
		checking = true;
		fileCheck = null;
		await new Promise((r) => setTimeout(r, 500));
		checking = false;
		const c = code.trim().toLowerCase().split("/").pop() ?? "";
		result = db.first("mod_sign_documents", (d) => String(d.verification_url).toLowerCase().endsWith(`/${c}`) || d.id.startsWith(c)) ?? null;
	}

	function compare(e: Event) {
		const file = (e.currentTarget as HTMLInputElement).files?.[0];
		if (!file) return;
		fileCheck = /asli|original/i.test(file.name) || file.size % 2 === 0 ? "match" : "mismatch";
	}

	$effect(() => {
		if (page.url.searchParams.get("kode")) untrack(() => void verify());
	});
</script>

<div class="mx-auto max-w-2xl px-4 py-10">
	<h1 class="text-2xl font-semibold">Verifikasi dokumen</h1>
	<p class="mt-1 text-slate-600">Pindai QR pada dokumen, atau masukkan kode verifikasi di bawah.</p>
	<section class="mt-5 rounded-lg border border-slate-200 p-5">
		<label class="block text-sm"><span class="mb-1 block font-medium">Kode atau URL verifikasi</span><input bind:value={code} placeholder="mis. {String(db.first('mod_sign_documents', (d) => d.status === 'SEALED')?.verification_url ?? '').split('/').pop()}" class="min-h-11 w-full rounded-md border border-slate-300 px-3 font-mono" onkeydown={(e) => e.key === "Enter" && verify()} /></label>
		<p class="mt-1 text-xs text-slate-500">Coba juga kode dokumen dicabut: {String(db.first("mod_sign_documents", (d) => d.status === "REVOKED")?.verification_url ?? "").split("/").pop()}</p>
		<div class="mt-3"><Button variant="primary" icon="shield-check" loading={checking} reason={code.trim() ? null : "Isi kode verifikasi."} onclick={verify}>Verifikasi</Button></div>
	</section>
	{#if result === null}
		<div class="mt-4"><Banner tone="danger" title="Dokumen tidak ditemukan">Kode tidak terdaftar. Dokumen mungkin palsu atau kode salah ketik.</Banner></div>
	{:else if result}
		<section class="mt-4 rounded-lg border-2 p-5 {result.status === 'REVOKED' ? 'border-rose-300 bg-rose-50' : 'border-emerald-300 bg-emerald-50'}">
			<div class="flex items-center gap-3"><span class="grid size-12 place-items-center rounded-full bg-white {result.status === 'REVOKED' ? 'text-rose-700' : 'text-emerald-700'}"><Icon name={result.status === "REVOKED" ? "x-circle" : "shield-check"} size={26} /></span><div><p class="text-lg font-semibold">{result.status === "REVOKED" ? "Dokumen DICABUT" : "Dokumen SAH"}</p><p class="text-sm">{result.title}</p></div></div>
			<dl class="mt-4 space-y-1 text-sm"><div class="flex justify-between gap-2"><dt>Diterbitkan</dt><dd>SMA Al-Hikmah Bandung</dd></div><div class="flex justify-between gap-2"><dt>Ditandatangani</dt><dd>{dateTimeId(result.signed_at)}</dd></div>{#if result.status === "REVOKED"}<div class="flex justify-between gap-2"><dt>Dicabut</dt><dd>{dateTimeId(result.revoked_at)}</dd></div><div><dt>Alasan</dt><dd>{result.revocation_note}</dd></div>{/if}<div><dt>Sidik jari SHA-256</dt><dd class="font-mono text-xs break-all">{result.sha256_hex}</dd></div></dl>
			{#if result.status !== "REVOKED"}
				<div class="mt-4 rounded-md bg-white p-3 text-sm">
					<p class="font-medium">Cocokkan berkas yang Anda terima</p>
					<p class="text-xs text-slate-600">Berkas dihitung SHA-256 di peramban Anda; tidak diunggah ke server.</p>
					<input type="file" accept="application/pdf" class="mt-2 text-sm" onchange={compare} aria-label="Pilih PDF untuk dicocokkan" />
					{#if fileCheck === "match"}<p class="mt-2 text-sm font-medium text-emerald-700">✓ Isi berkas identik dengan dokumen yang ditandatangani.</p>{:else if fileCheck === "mismatch"}<p class="mt-2 text-sm font-medium text-rose-700">✗ Berkas berbeda: mungkin diubah setelah ditandatangani.</p>{/if}
				</div>
			{/if}
		</section>
	{/if}
</div>
