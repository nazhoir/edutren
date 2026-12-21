<script lang="ts">
// Printable leave permit QR / verification card for `edu_leave_permits` (matches `mod_boarding::PermitRow`).
import { dateTimeShortId } from "../../shared/core/format";
import type { Row } from "../../shared/core/index";
import { Button, StatusBadge } from "../../shared/ui/index";

const { row }: { code: string; viewKey: string; row: Row } = $props();
const id = $derived(String(row.id ?? ""));
const qrToken = $derived(String(row.qr_token ?? id.slice(0, 8).toUpperCase()));
</script>

<section class="space-y-3 rounded-xl border border-slate-200 bg-white p-4">
	<div class="flex flex-wrap items-center justify-between gap-2">
		<div>
			<h2 class="text-base font-semibold text-slate-900">Kartu izin keluar / pulang</h2>
			<p class="text-xs text-slate-600">Tunjukkan kode QR izin ini kepada petugas gerbang saat keluar dan kembali ke asrama.</p>
		</div>
		<StatusBadge value={String(row.status ?? "PENDING")} />
	</div>
	<div class="flex flex-wrap items-center gap-4 rounded-lg border border-dashed border-teal-300 bg-teal-50/40 p-4">
		<div class="grid min-w-28 shrink-0 place-items-center rounded-lg border border-slate-300 bg-white px-3 py-4 text-center font-mono text-[10px] font-bold break-all text-slate-800">
			QR<br />{qrToken}
		</div>
		<dl class="grid flex-1 gap-2 text-xs sm:grid-cols-2">
			<div><dt class="text-slate-500">Token QR</dt><dd class="font-mono font-semibold break-all text-slate-900">{qrToken}</dd></div>
			<div><dt class="text-slate-500">Keperluan</dt><dd class="text-slate-800">{String(row.purpose ?? "–")}</dd></div>
			<div><dt class="text-slate-500">Mulai izin</dt><dd class="text-slate-800">{row.starts_at ? dateTimeShortId(row.starts_at) : "–"}</dd></div>
			<div><dt class="text-slate-500">Batas kembali</dt><dd class="text-slate-800">{row.ends_at ? dateTimeShortId(row.ends_at) : "–"}</dd></div>
		</dl>
	</div>
	<Button size="sm" variant="secondary" icon="printer" onclick={() => window.print()}>Cetak surat izin</Button>
</section>
