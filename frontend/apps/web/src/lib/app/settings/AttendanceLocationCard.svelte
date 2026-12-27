<script lang="ts">
// Point and radius that phone attendance is measured against, per institution.
import { onMount } from "svelte";
import { session } from "#lib";
import { controlClass } from "../../shared/ui/form/control";
import { Banner, Button } from "../../shared/ui/index";

interface Location {
	latitude: number | null;
	longitude: number | null;
	radius_m: number;
}

let latitude = $state("");
let longitude = $state("");
let radius = $state("100");
let ready = $state(false);
let busy = $state(false);
let locating = $state(false);
let notice = $state<string | null>(null);
let error = $state<string | null>(null);

function show(value: Location) {
	latitude = value.latitude === null ? "" : String(value.latitude);
	longitude = value.longitude === null ? "" : String(value.longitude);
	radius = String(value.radius_m);
}

/** `-6,2` and `-6.2` are the same number; a map copies "-6.2, 106.8" in one piece. */
function readPair() {
	const pair = latitude.trim().match(/^(-?\d+[.]\d+)\s*[,;]\s*(-?\d+[.]\d+)$/);
	if (pair) {
		latitude = pair[1] ?? "";
		longitude = pair[2] ?? "";
	}
}

const asNumber = (text: string) =>
	text.trim() === "" ? null : Number(text.trim().replace(",", "."));

onMount(async () => {
	try {
		const { data } = await session.client.apiWrite<Location>(
			"/settings/attendance-location",
			{ method: "GET" },
		);
		show(data);
		ready = true;
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal memuat lokasi presensi.";
	}
});

function useCurrent() {
	error = null;
	notice = null;
	if (!navigator.geolocation) {
		error = "Peramban ini tidak dapat membaca lokasi. Isi koordinat secara manual.";
		return;
	}
	locating = true;
	navigator.geolocation.getCurrentPosition(
		(position) => {
			latitude = position.coords.latitude.toFixed(6);
			longitude = position.coords.longitude.toFixed(6);
			notice = "Lokasi perangkat ini terisi. Periksa di peta, lalu simpan.";
			locating = false;
		},
		() => {
			error =
				"Lokasi tidak dapat dibaca. Izinkan akses lokasi di peramban, atau isi koordinat secara manual.";
			locating = false;
		},
		{ enableHighAccuracy: true, timeout: 15_000 },
	);
}

async function save(event: SubmitEvent) {
	event.preventDefault();
	readPair();
	error = null;
	notice = null;
	const body = {
		latitude: asNumber(latitude),
		longitude: asNumber(longitude),
		radius_m: Number(radius),
	};
	if (
		[body.latitude, body.longitude].some((n) => n !== null && Number.isNaN(n)) ||
		!Number.isInteger(body.radius_m)
	) {
		error = "Koordinat dan jarak harus berupa angka.";
		return;
	}
	busy = true;
	try {
		const { data } = await session.client.apiWrite<Location>(
			"/settings/attendance-location",
			{ method: "PUT", body: JSON.stringify(body) },
		);
		show(data);
		notice =
			data.latitude === null
				? "Lokasi dikosongkan. Presensi mandiri dari HP tidak dapat dipakai."
				: "Lokasi presensi disimpan dan langsung berlaku.";
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal menyimpan lokasi presensi.";
	} finally {
		busy = false;
	}
}

const mapUrl = $derived.by(() => {
	const lat = asNumber(latitude);
	const lon = asNumber(longitude);
	return lat === null || lon === null || Number.isNaN(lat) || Number.isNaN(lon)
		? null
		: `https://www.openstreetmap.org/?mlat=${lat}&mlon=${lon}#map=18/${lat}/${lon}`;
});
</script>

<section class="rounded-lg border border-slate-200 bg-white p-5">
	<h2 class="text-sm font-semibold text-slate-900">Lokasi presensi</h2>
	<p class="mt-1 text-xs text-slate-500">
		Pegawai hanya dapat mencatat jam masuk dan pulang dari aplikasi HP bila berada dalam jarak ini dari
		lembaga. Selama kosong, presensi mandiri dari HP tidak dapat dipakai.
	</p>
	{#if notice}<div class="mt-3"><Banner tone="success">{notice}</Banner></div>{/if}
	{#if error}<div class="mt-3"><Banner tone="danger">{error}</Banner></div>{/if}
	{#if ready}
		<form class="mt-4 space-y-4" onsubmit={save}>
			<div class="grid gap-3 sm:grid-cols-3">
				<label class="block text-sm">
					<span class="mb-1 block font-medium text-slate-900">Garis lintang</span>
					<input class={controlClass} inputmode="decimal" placeholder="-6.200000" bind:value={latitude} onchange={readPair} />
				</label>
				<label class="block text-sm">
					<span class="mb-1 block font-medium text-slate-900">Garis bujur</span>
					<input class={controlClass} inputmode="decimal" placeholder="106.816666" bind:value={longitude} />
				</label>
				<label class="block text-sm">
					<span class="mb-1 block font-medium text-slate-900">Jarak maksimal (meter)</span>
					<input class={controlClass} type="number" min="20" max="5000" bind:value={radius} />
				</label>
			</div>
			<p class="text-xs text-slate-500">
				Salin koordinat dari peta, misalnya "-6.200000, 106.816666", ke kolom garis lintang; keduanya terisi
				sekaligus.
				{#if mapUrl}
					<a class="font-medium text-teal-800 underline-offset-2 hover:underline" href={mapUrl} target="_blank" rel="noreferrer">Periksa di peta</a>
				{/if}
			</p>
			<div class="flex flex-wrap gap-2">
				<Button type="submit" variant="primary" icon="check" loading={busy}>Simpan lokasi</Button>
				<Button loading={locating} onclick={useCurrent}>Pakai lokasi perangkat ini</Button>
			</div>
		</form>
	{/if}
</section>
