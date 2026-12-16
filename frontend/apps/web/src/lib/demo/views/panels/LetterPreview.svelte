<script lang="ts">
	import { DEMO_TODAY, dateId, hijriDateId } from "../../core/format";
	import { db } from "../../data/db.svelte";
	import { FOUNDATION, unitIdentifiers, unitInfo } from "../../data/units";
	import Button from "../../ui/Button.svelte";
	import QrCode from "../../ui/QrCode.svelte";
	import type { PanelProps } from "./index";

	const { row }: PanelProps = $props();
	const doc = $derived(db.get("mod_sign_documents", row.sign_document_id));
	const unit = $derived(unitInfo(String(row.scope_id)));
</script>

<div class="space-y-3">
	<div class="flex justify-end print:hidden"><Button icon="printer" onclick={() => window.print()}>Cetak / PDF</Button></div>
	<article class="relative mx-auto max-w-2xl rounded-lg border border-slate-300 bg-white p-8 text-sm leading-relaxed text-slate-900 print:border-0">
		{#if row.status === "REVOKED"}<div class="absolute inset-0 grid place-items-center"><span class="-rotate-12 rounded border-4 border-rose-600 px-6 py-2 text-3xl font-bold text-rose-600 opacity-70">DICABUT</span></div>{/if}
		<header class="border-b-2 border-slate-800 pb-3 text-center">
			<p class="text-xs tracking-wide uppercase">{FOUNDATION.name}</p>
			<p class="text-lg font-bold">{unit?.name.toUpperCase() ?? "SMA AL-HIKMAH BANDUNG"}</p>
			<p class="text-xs">{unit?.address ?? "Jl. Pesantren No. 12, Bandung"} · {unitIdentifiers(unit)} · sma.alhikmah.sch.id</p>
		</header>
		<p class="mt-4 text-center font-semibold underline">{String(row.title).toUpperCase()}</p>
		<p class="text-center">Nomor: {row.status === "DRAFT" || row.status === "PENDING" ? "(diberikan setelah disetujui)" : row.letter_number}</p>
		<p class="mt-5 whitespace-pre-line">{row.body}</p>
		<p class="mt-4">Demikian surat ini dibuat untuk dipergunakan sebagaimana mestinya.</p>
		<div class="mt-8 flex items-end justify-between gap-6">
			{#if doc}<div class="text-center"><QrCode value={String(doc.verification_url)} size={96} label="QR verifikasi" /><p class="mt-1 text-[10px] text-slate-500">Pindai untuk verifikasi keaslian</p></div>{:else}<div class="text-xs text-slate-400">QR verifikasi muncul setelah ditandatangani</div>{/if}
			<div class="text-center">
				<p>Bandung, {unit?.calendar === "HIJRI" ? `${hijriDateId(doc?.signed_at ?? DEMO_TODAY)} / ${dateId(doc?.signed_at ?? DEMO_TODAY, "long")}` : `${dateId(doc?.signed_at ?? DEMO_TODAY, "long")} / ${hijriDateId(doc?.signed_at ?? DEMO_TODAY)}`}</p>
				<p>{unit?.head ?? "Kepala Sekolah"},</p>
				<div class="my-3 h-12">{#if doc}<p class="font-serif text-2xl text-teal-800 italic">ttd. elektronik</p>{/if}</div>
				<p class="font-semibold underline">Drs. Bambang Hermawan, M.Pd.</p>
			</div>
		</div>
	</article>
</div>
