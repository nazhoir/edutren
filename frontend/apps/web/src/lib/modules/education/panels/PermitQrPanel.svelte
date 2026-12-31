<script lang="ts">
// Printable leave permit card for `edu_leave_permits`; only the card goes on paper. The QR opens this permit, so the gate
// officer sees its current status and can record the return from their own phone.
import { onMount } from "svelte";
import { session } from "#lib";
import { page } from "$app/state";
import { loadPrintProfile } from "../../../print/loadProfile";
import PrintSheet from "../../../print/PrintSheet.svelte";
import { defaultProfile, resolveLayout } from "../../../print/profile";
import { dateTimeShortId } from "../../../shared/core/format";
import type { Row } from "../../../shared/core/index";
import { enumLabel } from "../../../shared/core/labels";
import { Button } from "../../../shared/ui/index";
import QrCode from "../../../shared/ui/QrCode.svelte";
import { relationLabel, relationPending } from "../../../app/data/relationLabels.svelte";
import { viewHref } from "../../../app/viewSlugs";

const { code, viewKey, row }: { code: string; viewKey: string; row: Row } =
	$props();
const link = $derived(`${page.url.origin}${viewHref(code, viewKey)}/${row.id}`);
const usable = $derived(row.status === "APPROVED");
const student = $derived(
	relationLabel("mod_students", row.student_id) ?? "Santri",
);
const naming = $derived(relationPending("mod_students", row.student_id));
const facts = $derived([
	["Nama", student],
	...(row.kind ? [["Jenis", enumLabel(row.kind)]] : []),
	["Keperluan", String(row.purpose ?? "–")],
	["Mulai izin", row.starts_at ? dateTimeShortId(row.starts_at) : "–"],
	["Batas kembali", row.ends_at ? dateTimeShortId(row.ends_at) : "–"],
]);

let profile = $state(defaultProfile());
const layout = $derived(resolveLayout(profile, "general"));
onMount(async () => {
	profile = await loadPrintProfile();
});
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
			<Button size="sm" variant="secondary" icon="printer" disabled={naming} onclick={() => window.print()}>Cetak kartu</Button>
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

{#if usable}
	<PrintSheet {layout} letterhead={false} preview={false}>
		<div class="permit">
			<div class="head">
				<strong>{session.activeContext?.workspace_name ?? ""}</strong>
				<span>KARTU IZIN</span>
			</div>
			<div class="body">
				<div class="qr"><QrCode value={link} label={`Kode QR izin ${student}`} /></div>
				<table>
					<tbody>
						{#each facts as [name, value] (name)}
							<tr><td class="name">{name}</td><td class:strong={name === "Nama" || name === "Batas kembali"}>{value}</td></tr>
						{/each}
					</tbody>
				</table>
			</div>
			<p class="note">Tunjukkan kartu ini kepada petugas gerbang saat keluar dan saat kembali.</p>
		</div>
	</PrintSheet>
{/if}

<style>
	/* One card to cut out, the same size on every paper that is wide enough. */
	.permit {
		box-sizing: border-box;
		width: 100%;
		max-width: 130mm;
		border: 0.3mm solid #000;
		border-radius: 2mm;
		padding: 4mm;
		font-size: 10pt;
		line-height: 1.35;
		break-inside: avoid;
	}
	.head {
		display: flex;
		justify-content: space-between;
		gap: 4mm;
		border-bottom: 0.3mm solid #000;
		padding-bottom: 2mm;
		margin-bottom: 3mm;
	}
	.body {
		display: flex;
		gap: 4mm;
		align-items: center;
	}
	.qr {
		width: 36mm;
		flex-shrink: 0;
	}
	td {
		padding: 0.5mm 0;
		vertical-align: top;
	}
	.name {
		width: 26mm;
	}
	.strong {
		font-weight: 700;
	}
	.permit .note {
		margin: 3mm 0 0;
		font-size: 8.5pt;
	}
</style>
