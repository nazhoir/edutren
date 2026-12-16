<script lang="ts">
	// Kartu izin keluar ber-QR untuk diperiksa petugas gerbang.
	import { dateTimeId } from "../core/format";
	import type { Row } from "../core/types";
	import { refLabel } from "../data/titles";
	import QrCode from "../ui/QrCode.svelte";
	import StatusBadge from "../ui/StatusBadge.svelte";

	interface Props {
		permit: Row;
	}

	const { permit }: Props = $props();
	const valid = $derived(permit.status === "APPROVED");
</script>

<article class="mx-auto flex max-w-sm flex-col items-center rounded-xl border-2 p-5 text-center {valid ? 'border-teal-600 bg-white' : 'border-slate-300 bg-slate-50'}">
	<p class="text-xs font-semibold tracking-wide text-slate-500 uppercase">Surat izin keluar asrama</p>
	<p class="mt-1 text-lg font-semibold">{refLabel("mod_students", permit.student_id)}</p>
	<div class="mt-3 {valid ? '' : 'opacity-30'}"><QrCode value="PERMIT:{permit.id.slice(0, 8)}" size={160} label="QR izin" /></div>
	<p class="mt-2 text-sm">{permit.purpose}</p>
	<p class="text-xs text-slate-600">{dateTimeId(permit.starts_at)} – {dateTimeId(permit.ends_at)}</p>
	<div class="mt-2"><StatusBadge value={permit.status} size="md" /></div>
	<p class="mt-2 text-xs text-slate-500">{valid ? "Tunjukkan QR ini kepada petugas gerbang saat keluar dan kembali." : permit.status === "REQUESTED" ? "QR aktif setelah izin disetujui musyrif." : permit.status === "RETURNED" ? "Santri sudah kembali; QR tidak berlaku." : "Izin ditolak; QR tidak berlaku."}</p>
</article>
