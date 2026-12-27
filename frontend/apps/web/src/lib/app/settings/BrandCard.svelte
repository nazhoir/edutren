<script lang="ts">
// Read-only: the brand and its paid services are managed on the Edutren dashboard and arrive
// with the license report.
import { onMount } from "svelte";
import { session } from "#lib";
import { brandImageUrl, type HostBrand } from "../../public";
import { dateTimeId } from "../../shared/core/format";
import { Banner, Button, EmptyState } from "../../shared/ui/index";

interface Branding {
	brand:
		| (HostBrand & {
				store_app: boolean;
				store_url: string | null;
				inherited: boolean;
		  })
		| null;
	checked_at: string | null;
	dashboard_url: string;
}

let data = $state<Branding | null>(null);
let loading = $state(true);
let refreshing = $state(false);
let error = $state<string | null>(null);
let notice = $state<string | null>(null);

const brand = $derived(data?.brand ?? null);

async function load() {
	loading = true;
	error = null;
	try {
		data = await session.client.getBranding<Branding>();
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal memuat merek aplikasi.";
	} finally {
		loading = false;
	}
}

async function refresh() {
	refreshing = true;
	error = null;
	notice = null;
	try {
		data = await session.client.refreshBranding<Branding>();
		notice = data.brand
			? "Merek terbaru sudah diambil dari dashboard."
			: "Dashboard terhubung, tetapi merek belum diisi di sana.";
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal mengambil merek terbaru.";
	} finally {
		refreshing = false;
	}
}

onMount(() => void load());
</script>

<section class="rounded-lg border border-slate-200 bg-white p-5">
	<div class="flex flex-wrap items-start justify-between gap-3">
		<div class="max-w-prose">
			<h2 class="text-sm font-semibold text-slate-900">Merek aplikasi</h2>
			<p class="mt-1 text-xs text-slate-600">
				Nama, logo, dan warna yang tampil di halaman masuk dan aplikasi mobile. Isinya diubah di
				dashboard Edutren, lalu diambil server ini setiap hari.
			</p>
		</div>
		<div class="flex flex-wrap gap-2">
			<Button loading={refreshing} onclick={() => void refresh()}>Ambil merek terbaru</Button>
			{#if data}
				<a
					href={data.dashboard_url}
					target="_blank"
					rel="noopener"
					class="inline-flex min-h-11 items-center rounded-md px-3 text-sm font-medium text-teal-800 underline underline-offset-2 hover:text-teal-900"
				>
					Ubah di dashboard
				</a>
			{/if}
		</div>
	</div>

	{#if error}
		<div class="mt-4"><Banner tone="danger">{error}</Banner></div>
	{:else if notice}
		<div class="mt-4"><Banner tone="success">{notice}</Banner></div>
	{/if}

	{#if loading}
		<p class="py-10 text-center text-sm text-slate-500">Memuat merek aplikasi…</p>
	{:else if brand}
		<div class="mt-5 flex items-center gap-4">
			{#if brand.logo_path}
				<img
					src={brandImageUrl(brand.logo_path)}
					alt="Logo {brand.display_name}"
					width="64"
					height="64"
					class="size-16 rounded-md bg-white object-contain"
				/>
			{/if}
			<div class="min-w-0">
				<p class="truncate text-lg font-semibold text-slate-900">{brand.display_name}</p>
				{#if brand.inherited}
					<p class="text-xs text-slate-600">Memakai merek yayasan.</p>
				{/if}
			</div>
		</div>
		<dl class="mt-4 grid gap-x-6 gap-y-3 text-sm sm:grid-cols-2">
			<div>
				<dt class="text-xs text-slate-500">Warna utama</dt>
				<dd class="mt-0.5 flex items-center gap-2 text-slate-900">
					<span
						class="size-5 rounded border border-slate-300"
						style:background-color={brand.primary_color}
						aria-hidden="true"
					></span>
					{brand.primary_color}
				</dd>
			</div>
			<div>
				<dt class="text-xs text-slate-500">Logo</dt>
				<dd class="mt-0.5 text-slate-900">
					{brand.logo_path ? "Terpasang" : "Belum ada di server ini"}
				</dd>
			</div>
			<div>
				<dt class="text-xs text-slate-500">Pasang dari browser (PWA)</dt>
				<dd class="mt-0.5 text-slate-900">
					{brand.pwa ? "Memakai nama dan ikon lembaga" : "Memakai nama dan ikon Edutren"}
				</dd>
			</div>
			<div>
				<dt class="text-xs text-slate-500">Aplikasi sendiri di Play Store</dt>
				<dd class="mt-0.5 text-slate-900">
					{#if !brand.store_app}
						Tidak dipesan
					{:else if brand.store_url}
						<a
							href={brand.store_url}
							target="_blank"
							rel="noopener"
							class="font-medium text-teal-800 underline underline-offset-2">Buka di Play Store</a
						>
					{:else}
						Sedang disiapkan
					{/if}
				</dd>
			</div>
		</dl>
	{:else if data}
		<EmptyState
			title="Merek belum diisi"
			description="Aplikasi memakai tampilan Edutren. Isi nama, warna, dan logo di dashboard, lalu pilih Ambil merek terbaru."
		/>
	{:else}
		<div class="py-8 text-center">
			<Button onclick={() => void load()}>Muat ulang</Button>
		</div>
	{/if}

	{#if data?.checked_at}
		<p class="mt-5 text-xs text-slate-500">
			Laporan lisensi terakhir: {dateTimeId(data.checked_at)}
		</p>
	{/if}
</section>
