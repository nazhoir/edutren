<script lang="ts">
// Digital signature verification panel for `mod_sign_documents`.
import type { Row } from "../../shared/core/index";
import { Banner, Button, Icon, StatusBadge } from "../../shared/ui/index";

const { row }: { code: string; viewKey: string; row: Row } = $props();

let notice = $state<string | null>(null);
const id = $derived(String(row.id ?? ""));
const verifyPath = $derived(id ? `/verify/${encodeURIComponent(id)}` : "");
const verifyUrl = $derived(
	String(row.verification_url ?? "") ||
		(typeof window !== "undefined" && verifyPath
			? `${window.location.origin}${verifyPath}`
			: verifyPath),
);
const sha256 = $derived(String(row.sha256_hex ?? "–"));

async function copyLink() {
	try {
		await navigator.clipboard.writeText(verifyUrl);
		notice = "Tautan verifikasi disalin.";
	} catch {
		notice = `Salin manual: ${verifyUrl}`;
	}
}
</script>

<section class="space-y-3 rounded-xl border border-slate-200 bg-white p-4">
	<div class="flex flex-wrap items-center justify-between gap-2">
		<div>
			<h2 class="text-base font-semibold text-slate-900">Verifikasi keaslian dokumen</h2>
			<p class="text-xs text-slate-600">Tautan publik dan sidik jari SHA-256 untuk memvalidasi tanda tangan digital dokumen ini.</p>
		</div>
		<StatusBadge value={String(row.status ?? "SIGNED")} />
	</div>
	{#if notice}<Banner tone="success" onDismiss={() => (notice = null)}>{notice}</Banner>{/if}
	<dl class="grid gap-2 rounded-lg bg-slate-50 p-3 text-xs sm:grid-cols-2">
		<div>
			<dt class="text-slate-500">ID Dokumen</dt>
			<dd class="font-mono text-slate-900">{id || "–"}</dd>
		</div>
		<div>
			<dt class="text-slate-500">SHA-256</dt>
			<dd class="truncate font-mono text-slate-900" title={sha256}>{sha256}</dd>
		</div>
	</dl>
	{#if verifyPath}
		<div class="flex flex-wrap gap-2">
			<Button size="sm" variant="primary" href={verifyPath} icon="external-link">Buka halaman verifikasi</Button>
			<Button size="sm" variant="secondary" onclick={() => void copyLink()}>
				<Icon name="copy" size={14} /> Salin tautan
			</Button>
		</div>
	{/if}
</section>
