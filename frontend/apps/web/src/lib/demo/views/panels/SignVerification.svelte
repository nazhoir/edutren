<script lang="ts">
	import { dateTimeId } from "../../core/format";
	import { refLabel } from "../../data/titles";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import QrCode from "../../ui/QrCode.svelte";
	import type { PanelProps } from "./index";

	const { row }: PanelProps = $props();
	const code = $derived(String(row.verification_url).split("/").pop() ?? row.id.slice(0, 8));
</script>

<div class="grid gap-4 lg:grid-cols-[1fr_16rem]">
	<section class="space-y-3 rounded-lg border border-slate-200 bg-white p-4 text-sm">
		{#if row.status === "REVOKED"}
			<Banner tone="danger" title="Dokumen dicabut">Dicabut {dateTimeId(row.revoked_at)} oleh {refLabel("core_users", row.revoked_by)}: {row.revocation_note}</Banner>
		{:else}
			<Banner tone="success" title="Tersegel">Ditandatangani {refLabel("core_users", row.signed_by)} pada {dateTimeId(row.signed_at)}.</Banner>
		{/if}
		<dl class="space-y-2">
			<div><dt class="text-xs text-slate-500">SHA-256 dokumen</dt><dd class="font-mono text-xs break-all">{row.sha256_hex}</dd></div>
			<div><dt class="text-xs text-slate-500">URL verifikasi publik</dt><dd class="text-xs break-all text-teal-800">{row.verification_url}</dd></div>
			<div><dt class="text-xs text-slate-500">Jejak penandatanganan</dt><dd class="text-xs">IP {row.ip_address ?? "—"} · {row.user_agent ?? "—"}</dd></div>
		</dl>
		<Button href="/demo/public/verifikasi?kode={code}" icon="shield-check">Uji halaman verifikasi publik</Button>
	</section>
	<section class="flex flex-col items-center rounded-lg border border-slate-200 bg-white p-4 text-center">
		<QrCode value={String(row.verification_url)} size={150} label="QR verifikasi" />
		<p class="mt-2 font-mono text-xs">{code}</p>
		<p class="text-xs text-slate-500">QR dibubuhkan pada PDF</p>
	</section>
</div>
