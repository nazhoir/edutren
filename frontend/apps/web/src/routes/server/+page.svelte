<script lang="ts">
	import { onMount } from "svelte";
	import { goto } from "$app/navigation";
	import { PostrenApiError } from "@postren/api-client";
	import { ErrorState, LoadingState } from "@postren/ui";
	import { session } from "#lib";

	let baseUrls = $state<Record<string, string>>({});
	let loading = $state(true);
	let saving = $state(false);
	let restartBusy = $state(false);
	let restartNeeded = $state(false);
	let errorMessage = $state<string | null>(null);
	let notice = $state<string | null>(null);

	const services = $derived(Object.keys(baseUrls).sort());

	async function load() {
		if (!session.hasSession()) {
			await goto("/login");
			return;
		}
		loading = true;
		errorMessage = null;
		try {
			const settings = await session.client.getModulePlacements();
			baseUrls = Object.fromEntries(
				settings.placements.map((item) => [item.service, item.base_url ?? ""]),
			);
		} catch (err) {
			errorMessage =
				err instanceof PostrenApiError
					? err.message
					: "Gagal memuat penempatan modul.";
			if (err instanceof PostrenApiError && err.status === 403) {
				await goto("/apps");
			}
		} finally {
			loading = false;
		}
	}

	async function handleSubmit(event: SubmitEvent) {
		event.preventDefault();
		errorMessage = null;
		notice = null;
		saving = true;
		try {
			const res = await session.client.updateModulePlacements({
				placements: services.map((service) => ({
					service,
					base_url: baseUrls[service].trim() || null,
				})),
			});
			restartNeeded = res.restart_required;
			notice = "Penempatan modul tersimpan.";
		} catch (err) {
			errorMessage =
				err instanceof PostrenApiError
					? err.message
					: "Gagal menyimpan penempatan modul.";
		} finally {
			saving = false;
		}
	}

	async function restartService() {
		restartBusy = true;
		errorMessage = null;
		try {
			await session.client.restartServer();
			restartNeeded = false;
			notice = "Layanan sedang di-restart. Muat ulang halaman ini beberapa detik lagi.";
		} catch (err) {
			errorMessage =
				err instanceof PostrenApiError ? err.message : "Gagal me-restart layanan.";
		} finally {
			restartBusy = false;
		}
	}

	onMount(() => {
		void load();
	});
</script>

<svelte:head>
	<title>Server Modul | Postren</title>
</svelte:head>

<div class="mx-auto max-w-4xl space-y-6">
	<div>
		<h1 class="text-2xl font-bold text-slate-900">Server Modul</h1>
		<p class="mt-1 text-sm text-slate-600">
			Kosongkan alamat untuk menjalankan modul di server inti. Isi dengan alamat node lain
			agar proses modul itu dilayani server tersebut, mis.
			<code>https://node-2.contoh.id</code>. Satu domain tetap bisa memuat modul dari server
			berbeda.
		</p>
	</div>

	{#if errorMessage}
		<ErrorState title="Pengaturan Server Belum Tersimpan" message={errorMessage} onRetry={load} />
	{/if}

	{#if notice}
		<div
			class="rounded-lg border border-teal-200 bg-teal-50 px-4 py-3 text-sm font-medium text-teal-900"
		>
			{notice}
		</div>
	{/if}

	{#if restartNeeded}
		<div class="rounded-lg border border-amber-300 bg-amber-50 px-4 py-3 text-sm text-amber-950">
			<p class="font-semibold">Penempatan baru berlaku setelah layanan di-restart.</p>
			<p class="mt-1">
				Jika tombol ditolak, jalankan <code>systemctl restart postren</code> di server.
			</p>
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

	{#if loading}
		<LoadingState label="Memuat penempatan modul..." />
	{:else}
		<form onsubmit={handleSubmit} class="space-y-6">
			<fieldset class="rounded-xl border border-slate-200 bg-white p-5">
				<legend class="px-1 text-sm font-semibold text-slate-900">Penempatan per Modul</legend>
				<p class="mt-2 text-sm text-slate-600">
					Alamat node tanpa path, hanya <code>https://host</code> atau
					<code>http://127.0.0.1:port</code>. Perubahan menunggu restart layanan.
				</p>
				<div class="mt-4 space-y-3">
					{#each services as service (service)}
						<div class="grid gap-2 sm:grid-cols-[16rem_1fr] sm:items-center">
							<label
								for={`service-${service}`}
								class="block font-mono text-sm font-medium text-slate-800"
							>
								{service}
							</label>
							<input
								id={`service-${service}`}
								type="url"
								bind:value={baseUrls[service]}
								placeholder="lokal (127.0.0.1)"
								class="min-h-11 w-full rounded-md border border-slate-300 px-3 py-2 font-mono text-sm text-slate-900 focus:border-teal-700"
							/>
						</div>
					{/each}
				</div>
			</fieldset>

			<button
				type="submit"
				disabled={saving}
				class="min-h-11 cursor-pointer rounded-md bg-teal-700 px-4 py-2 text-sm font-semibold text-white hover:bg-teal-800 disabled:cursor-not-allowed disabled:opacity-60"
			>
				{saving ? "Menyimpan..." : "Simpan Penempatan"}
			</button>
		</form>
	{/if}
</div>
