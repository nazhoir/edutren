<script lang="ts">
	import { onMount } from "svelte";
	import { goto } from "$app/navigation";
	import { EdutrenApiError } from "@edutren/api-client";
	import { ErrorState, LoadingState } from "@edutren/ui";
	import PageHeader from "../../lib/demo/ui/PageHeader.svelte";
	import { session } from "#lib";

	// base_url dibiarkan string agar bisa langsung di-bind ke input.
	type PlacementRow = { service: string; name: string; base_url: string };

	let placements = $state<PlacementRow[]>([]);
	let loading = $state(true);
	let saving = $state(false);
	let restartBusy = $state(false);
	let restartNeeded = $state(false);
	let errorMessage = $state<string | null>(null);
	let notice = $state<string | null>(null);

	async function load() {
		if (!session.hasSession()) {
			await goto("/login");
			return;
		}
		loading = true;
		errorMessage = null;
		try {
			const settings = await session.client.getModulePlacements();
			placements = settings.placements.map((item) => ({
				service: item.service,
				name: item.name,
				base_url: item.base_url ?? "",
			}));
		} catch (err) {
			errorMessage =
				err instanceof EdutrenApiError
					? err.message
					: "Gagal memuat penempatan modul.";
			if (err instanceof EdutrenApiError && err.status === 403) {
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
				placements: placements.map((item) => ({
					service: item.service,
					base_url: item.base_url?.trim() || null,
				})),
			});
			restartNeeded = res.restart_required;
			notice = "Penempatan modul tersimpan.";
		} catch (err) {
			errorMessage =
				err instanceof EdutrenApiError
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
				err instanceof EdutrenApiError ? err.message : "Gagal me-restart layanan.";
		} finally {
			restartBusy = false;
		}
	}

	onMount(() => {
		void load();
	});
</script>

<svelte:head>
	<title>Server Modul | Edutren</title>
</svelte:head>

<div class="space-y-6">
	<PageHeader
		title="Server modul"
		description="Kosongkan alamat untuk menjalankan modul di server inti, atau isi alamat node lain untuk menyebarkan beban per modul."
		icon="server"
		crumbs={[{ label: "Admin", href: "/" }, { label: "Server" }]}
	/>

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
				Jika tombol ditolak, jalankan <code>systemctl restart edutren</code> di server.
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
					{#each placements as item (item.service)}
						<div class="grid gap-2 sm:grid-cols-[16rem_1fr] sm:items-center">
							<label
								for={`service-${item.service}`}
								class="block text-sm font-medium text-slate-800"
							>
								{item.name}
								<span class="block font-mono text-xs font-normal text-slate-500">
									{item.service}
								</span>
							</label>
							<input
								id={`service-${item.service}`}
								type="url"
								bind:value={item.base_url}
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
