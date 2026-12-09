<script lang="ts">
	import { onMount } from "svelte";
	import { goto } from "$app/navigation";
	import { page } from "$app/state";
	import { type AppCatalogItem, PostrenApiError } from "@postren/api-client";
	import { EmptyState, ErrorState, LoadingState } from "@postren/ui";
	import { session } from "#lib";

	let apps = $state<AppCatalogItem[]>([]);
	let loading = $state(true);
	let errorMessage = $state<string | null>(null);
	let actionNotice = $state<string | null>(null);
	let busyCode = $state<string | null>(null);
	let search = $state("");
	let restartNeeded = $state(false);
	let restartBusy = $state(false);
	let binaryErrors = $state<string[]>([]);

	// Langkah pilih modul setelah onboarding selesai.
	const setupMode = $derived(page.url.searchParams.get("setup") === "1");

	const filteredApps = $derived(
		apps.filter((app) => {
			const q = search.trim().toLowerCase();
			if (!q) {
				return true;
			}
			return (
				app.name.toLowerCase().includes(q) ||
				app.code.toLowerCase().includes(q) ||
				app.summary.toLowerCase().includes(q)
			);
		}),
	);

	function moduleName(code: string) {
		return apps.find((item) => item.code === code)?.name ?? code;
	}

	// Modul dengan prasyarat belum aktif tidak bisa dipasang dari katalog.
	function missingDependencies(item: AppCatalogItem) {
		return item.depends_on.filter(
			(code) => !apps.find((candidate) => candidate.code === code)?.is_enabled,
		);
	}

	async function loadCatalog() {
		if (!session.hasSession()) {
			await goto("/login");
			return;
		}
		loading = true;
		errorMessage = null;
		try {
			apps = await session.client.listApps();
		} catch (err) {
			errorMessage =
				err instanceof PostrenApiError
					? err.message
					: "Gagal memuat daftar modul.";
		} finally {
			loading = false;
		}
	}

	async function toggleModule(item: AppCatalogItem) {
		busyCode = item.code;
		errorMessage = null;
		actionNotice = null;
		try {
			if (item.is_enabled) {
				await session.client.disableApp(item.code);
				actionNotice = `Modul ${item.name} dinonaktifkan.`;
			} else {
				const res = await session.client.installApp(item.code);
				actionNotice = `Modul aktif: ${res.installed_modules.join(", ")}.`;
				binaryErrors = res.binary_errors ?? [];
				restartNeeded = res.restart_required;
			}
			await loadCatalog();
			await session.hydrate();
		} catch (err) {
			errorMessage =
				err instanceof PostrenApiError
					? err.message
					: "Gagal memperbarui status modul.";
		} finally {
			busyCode = null;
		}
	}

	async function restartService() {
		restartBusy = true;
		errorMessage = null;
		try {
			await session.client.restartServer();
			actionNotice = "Layanan sedang di-restart. Tunggu sekitar 5 detik lalu muat ulang halaman ini.";
			restartNeeded = false;
		} catch (err) {
			errorMessage =
				err instanceof PostrenApiError ? err.message : "Gagal me-restart layanan.";
		} finally {
			restartBusy = false;
		}
	}

	onMount(() => {
		void loadCatalog();
	});
</script>

<svelte:head>
	<title>Katalog Modul | Postren</title>
</svelte:head>

<div class="space-y-6">
	<div class="flex flex-wrap items-end justify-between gap-4">
		<div>
			<h1 class="text-2xl font-bold text-slate-900">Katalog Modul Postren (Apps)</h1>
			<p class="mt-1 text-sm text-slate-600">
				Pilih dan aktifkan modul sesuai kebutuhan lembaga Anda. Prasyarat modul terpasang otomatis.
			</p>
		</div>

		<div class="w-full sm:w-72">
			<label for="app-search" class="sr-only">Cari modul</label>
			<input
				id="app-search"
				type="search"
				placeholder="Cari modul (misal: payroll, cbt, wallet)..."
				bind:value={search}
				class="min-h-11 w-full rounded-md border border-slate-300 bg-white px-3 py-2 text-sm text-slate-900 focus:border-teal-700"
			/>
		</div>
	</div>

	{#if setupMode}
		<div
			class="rounded-lg border border-teal-200 bg-teal-50 px-4 py-3 text-sm text-teal-900"
		>
			<p class="font-semibold">Ruang kerja siap. Pilih modul yang ingin dipakai.</p>
			<p class="mt-1 text-teal-800">
				Modul yang tampil sudah disesuaikan dengan jenis ruang kerja Anda. Modul yang
				prasyaratnya belum aktif akan menunggu sampai prasyarat itu dipasang. Setelah selesai,
				lanjutkan ke pengaturan domain.
			</p>
			<button
				type="button"
				onclick={() => void goto("/domain?setup=1")}
				class="mt-3 min-h-11 cursor-pointer rounded-md bg-teal-700 px-4 py-2 text-sm font-semibold text-white hover:bg-teal-800"
			>
				Lanjut: Atur Domain Aplikasi
			</button>
		</div>
	{/if}

	{#if actionNotice}
		<div class="rounded-lg border border-teal-200 bg-teal-50 px-4 py-3 text-sm font-medium text-teal-900">
			{actionNotice}
		</div>
	{/if}

	{#if restartNeeded}
		<div class="rounded-lg border border-amber-300 bg-amber-50 px-4 py-3 text-sm text-amber-950">
			<p class="font-semibold">Binary modul sudah disiapkan di server.</p>
			<p class="mt-1">
				Proses modul baru berjalan setelah layanan inti di-restart. Hanya admin global yang
				dapat melakukan restart dari sini; jika tombol ditolak, jalankan
				<code>systemctl restart postren</code> di server.
			</p>
			{#if binaryErrors.length > 0}
				<ul class="mt-2 list-disc pl-5 text-xs text-amber-900">
					{#each binaryErrors as binaryError (binaryError)}
						<li>{binaryError}</li>
					{/each}
				</ul>
			{/if}
			<button
				type="button"
				disabled={restartBusy}
				onclick={() => void restartService()}
				class="mt-3 min-h-11 cursor-pointer rounded-md bg-amber-800 px-4 py-2 text-sm font-semibold text-white hover:bg-amber-900 disabled:cursor-not-allowed disabled:opacity-60"
			>
				{restartBusy ? "Me-restart..." : "Restart Layanan"}
			</button>
		</div>
	{/if}

	{#if errorMessage}
		<ErrorState message={errorMessage} onRetry={loadCatalog} />
	{/if}

	{#if loading}
		<LoadingState label="Memuat katalog modul..." />
	{:else if !session.activeContext}
		<EmptyState
			title="Belum Ada Ruang Kerja Aktif"
			description="Buat Yayasan atau Lembaga Pendidikan terlebih dahulu untuk mulai mengaktifkan modul."
			actionLabel="Buat Ruang Kerja"
			onAction={() => void goto("/onboarding")}
		/>
	{:else if filteredApps.length === 0}
		<EmptyState
			title="Modul Tidak Ditemukan"
			description="Tidak ada modul yang cocok dengan kata kunci pencarian Anda."
		/>
	{:else}
		<div class="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
			{#each filteredApps as item (item.code)}
				{@const missing = missingDependencies(item)}
				<article class="flex flex-col justify-between rounded-xl border border-slate-200 bg-white p-5">
					<div>
						<div class="flex items-start justify-between gap-2">
							<h2 class="text-base font-semibold text-slate-900">{item.name}</h2>
							<span
								class="rounded px-2 py-0.5 text-xs font-medium {item.is_enabled
									? 'bg-teal-100 text-teal-900'
									: 'bg-slate-100 text-slate-700'}"
							>
								{item.is_enabled ? "Aktif" : "Nonaktif"}
							</span>
						</div>
						<p class="mt-2 text-sm text-slate-600">{item.summary}</p>
						{#if item.depends_on.length > 0}
							<p class="mt-3 text-xs text-slate-500">
								Prasyarat: {item.depends_on.map(moduleName).join(", ")}
							</p>
						{/if}
						{#if !item.is_enabled && missing.length > 0}
							<p class="mt-2 rounded-md bg-amber-50 px-2 py-1.5 text-xs text-amber-900">
								{item.name} memerlukan {missing.map(moduleName).join(", ")} aktif lebih dahulu.
							</p>
						{/if}
					</div>

					<div class="mt-4 space-y-2 border-t border-slate-100 pt-3">
						{#if item.is_enabled}
							<a
								href={`/modules/${item.code}`}
								class="inline-flex min-h-11 w-full items-center justify-center rounded-md border border-teal-700 px-3 py-2 text-sm font-semibold text-teal-800 hover:bg-teal-50"
							>
								Buka Modul
							</a>
						{/if}
						<button
							type="button"
							disabled={busyCode === item.code || (!item.is_enabled && missing.length > 0)}
							onclick={() => void toggleModule(item)}
							class="min-h-11 w-full cursor-pointer rounded-md px-3 py-2 text-sm font-semibold {item.is_enabled
								? 'border border-slate-300 bg-white text-slate-700 hover:bg-slate-50'
								: 'bg-teal-700 text-white hover:bg-teal-800'} disabled:cursor-not-allowed disabled:opacity-60"
						>
							{#if busyCode === item.code}
								Memproses...
							{:else if item.is_enabled}
								Nonaktifkan
							{:else if missing.length > 0}
								Menunggu Prasyarat
							{:else}
								Pasang Modul
							{/if}
						</button>
					</div>
				</article>
			{/each}
		</div>
	{/if}
</div>
