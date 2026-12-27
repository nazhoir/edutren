<script lang="ts">
// Printable leave permit card for `edu_leave_permits`. The QR opens this permit, so the gate
// officer sees its current status and can record the return from their own phone.
import { page } from "$app/state";
import { dateTimeShortId } from "../../../shared/core/format";
import type { Row } from "../../../shared/core/index";
import { Button } from "../../../shared/ui/index";
import QrCode from "../../../shared/ui/QrCode.svelte";
import { relationLabel } from "../../../app/data/relationLabels.svelte";
import { viewHref } from "../../../app/viewSlugs";

const { code, viewKey, row }: { code: string; viewKey: string; row: Row } =
	$props();
const link = $derived(`${page.url.origin}${viewHref(code, viewKey)}/${row.id}`);
const usable = $derived(row.status === "APPROVED");
const student = $derived(
	relationLabel("mod_students", row.student_id) ?? "Santri",
);
</script>

<section class="space-y-4 rounded-xl border border-slate-200 bg-white p-5">
	<div class="flex flex-wrap items-start justify-between gap-2">
		<div>
			<h2 class="text-base font-semibold text-slate-900">Kartu izin</h2>
			<p class="text-xs text-slate-600">
				{usable
					? "Petugas gerbang memindai kode ini untuk membuka izin dan mencatat kepulangan."
					: "Kode QR muncul setelah izin disetujui dan hilang setelah santri kembali."}
			</p>
		</div>
		{#if usable}
			<Button size="sm" variant="secondary" icon="printer" onclick={() => window.print()}>Cetak kartu</Button>
		{/if}
	</div>
	{#if usable}
		<div class="flex flex-wrap items-center gap-5">
			<div class="w-40 shrink-0 rounded-lg border border-slate-300 bg-white p-1">
				<QrCode value={link} label={`Kode QR izin ${student}`} />
			</div>
			<dl class="grid flex-1 gap-3 text-sm sm:grid-cols-2">
				<div><dt class="text-xs text-slate-600">Nama</dt><dd class="font-medium text-slate-900">{student}</dd></div>
				<div><dt class="text-xs text-slate-600">Keperluan</dt><dd class="text-slate-900">{String(row.purpose ?? "–")}</dd></div>
				<div><dt class="text-xs text-slate-600">Mulai izin</dt><dd class="text-slate-900">{row.starts_at ? dateTimeShortId(row.starts_at) : "–"}</dd></div>
				<div><dt class="text-xs text-slate-600">Batas kembali</dt><dd class="font-semibold text-slate-900">{row.ends_at ? dateTimeShortId(row.ends_at) : "–"}</dd></div>
			</dl>
		</div>
	{/if}
</section>
