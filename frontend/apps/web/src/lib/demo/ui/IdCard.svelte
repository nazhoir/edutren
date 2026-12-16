<script lang="ts">
	// Kartu identitas CR80 (85,6 × 54 mm) sisi depan/belakang.
	import { dateId } from "../core/format";
	import Avatar from "./Avatar.svelte";
	import QrCode from "./QrCode.svelte";

	interface Props {
		name: string;
		role: string;
		idNumber: string;
		unit?: string;
		side?: "front" | "back";
		color?: string;
		validUntil?: unknown;
		qr?: string;
		status?: string;
		showPhoto?: boolean;
		rules?: boolean;
		scale?: number;
	}

	const { name, role, idNumber, unit = "SMA Al-Hikmah", side = "front", color = "#0F766E", validUntil, qr = "POSTREN", status = "ACTIVE", showPhoto = true, rules = true, scale = 1 }: Props = $props();
	// Kartu CR80 (340×214 pada skala 1) mengecil mengikuti lebar wadah agar tidak melebarkan halaman di ponsel.
	let box = $state(0);
	const fit = $derived(box > 0 ? Math.min(scale, box / 340) : scale);
</script>

<div class="max-w-full min-w-0" style="width: {340 * scale}px" bind:clientWidth={box}>
<div class="relative overflow-hidden rounded-xl text-white shadow-md print:shadow-none" style="width: {340 * fit}px; height: {214 * fit}px; background: {side === 'front' ? color : '#ffffff'}; font-size: {fit * 100}%" role="img" aria-label="Kartu {side === 'front' ? 'depan' : 'belakang'}: {name}">
	{#if side === "front"}
		<div class="flex h-full flex-col p-4" style="padding: {16 * fit}px">
			<div class="flex items-center justify-between text-[11px] font-semibold tracking-wide uppercase opacity-90"><span>{unit}</span><span>Kartu {role}</span></div>
			<div class="mt-auto flex items-end gap-3">
				{#if showPhoto}<div class="rounded-lg bg-white/90 p-1"><Avatar {name} size="lg" /></div>{/if}
				<div class="min-w-0">
					<p class="truncate text-base leading-tight font-semibold">{name}</p>
					<p class="text-xs opacity-90">{idNumber}</p>
					{#if validUntil}<p class="text-[10px] opacity-80">Berlaku s.d. {dateId(validUntil)}</p>{/if}
				</div>
			</div>
		</div>
		{#if status !== "ACTIVE"}<div class="absolute inset-0 grid place-items-center bg-slate-900/60"><span class="-rotate-12 rounded border-2 border-white px-3 py-1 text-lg font-bold tracking-widest uppercase">{status === "REVOKED" ? "Dicabut" : "Kedaluwarsa"}</span></div>{/if}
	{:else}
		<div class="flex h-full gap-3 p-4 text-slate-800" style="padding: {16 * fit}px">
			<div class="flex flex-col items-center justify-center"><QrCode value={qr} size={96 * fit} label="QR kartu" /><p class="mt-1 text-[9px] text-slate-500">Pindai untuk presensi & dompet</p></div>
			{#if rules}
				<ul class="flex-1 list-inside list-disc text-[9.5px] leading-snug text-slate-700">
					<li>Kartu wajib dibawa selama di lingkungan sekolah.</li>
					<li>Dipakai untuk presensi, perpustakaan, kantin, dan ujian.</li>
					<li>Bila hilang, laporkan ke TU untuk pemblokiran.</li>
					<li>Kartu ini milik {unit}.</li>
				</ul>
			{/if}
		</div>
	{/if}
</div>
</div>
