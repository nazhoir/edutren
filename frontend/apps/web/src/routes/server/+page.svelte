<script lang="ts">
import { EdutrenApiError, type ReadinessDto } from "@edutren/api-client";
import { ErrorState, LoadingState } from "@edutren/ui";
import { onMount } from "svelte";
import { session } from "#lib";
import { goto } from "$app/navigation";
import { gotoLogin } from "../../lib/app/navigation";
import EdutrenSsoSettingsCard from "../../lib/app/EdutrenSsoSettingsCard.svelte";
import SecuritySettingsCard from "../../lib/app/SecuritySettingsCard.svelte";
import StorageEmailSettingsCard from "../../lib/app/StorageEmailSettingsCard.svelte";
import VersionUpdateCard from "../../lib/app/VersionUpdateCard.svelte";
import Banner from "../../lib/shared/ui/Banner.svelte";
import { controlMonoClass } from "../../lib/shared/ui/form/control";
import Icon from "../../lib/shared/ui/Icon.svelte";
import PageHeader from "../../lib/shared/ui/PageHeader.svelte";

// base_url is left as a string so it can be bound straight to the input.
type PlacementRow = { service: string; name: string; base_url: string };

let placements = $state<PlacementRow[]>([]);
let loading = $state(true);
let saving = $state(false);
let restartBusy = $state(false);
let restartNeeded = $state(false);
let errorMessage = $state<string | null>(null);
let notice = $state<string | null>(null);
// F-23: server readiness checklist (superadmin only).
let readiness = $state<ReadinessDto | null>(null);
let readinessError = $state<string | null>(null);
let readinessForbidden = $state(false);

async function load() {
	if (!session.hasSession()) {
		await gotoLogin();
		return;
	}
	loading = true;
	errorMessage = null;
	readinessError = null;
	readinessForbidden = false;
	// Server readiness is loaded separately: its failure does not block
	// the module placement settings.
	const [settingsRes, readinessRes] = await Promise.allSettled([
		session.client.getModulePlacements(),
		session.client.systemReadiness(),
	]);
	if (readinessRes.status === "fulfilled") {
		readiness = readinessRes.value;
	} else if (
		readinessRes.reason instanceof EdutrenApiError &&
		readinessRes.reason.status === 403
	) {
		readiness = null;
		readinessForbidden = true;
	} else {
		readiness = null;
		readinessError =
			readinessRes.reason instanceof EdutrenApiError
				? readinessRes.reason.message
				: "Gagal memuat kesiapan server.";
	}
	try {
		if (settingsRes.status === "rejected") {
			throw settingsRes.reason;
		}
		const settings = settingsRes.value;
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
		notice =
			"Layanan sedang di-restart. Muat ulang halaman ini beberapa detik lagi.";
	} catch (err) {
		errorMessage =
			err instanceof EdutrenApiError
				? err.message
				: "Gagal me-restart layanan.";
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

	{#if readiness}
		<section class="rounded-xl border border-slate-200 bg-white p-5" aria-labelledby="readiness-title">
			<div class="flex flex-wrap items-start justify-between gap-3">
				<div>
					<h2 id="readiness-title" class="text-sm font-semibold text-slate-900">Kesiapan server</h2>
					<p class="mt-1 text-sm text-slate-600">
						{readiness.production
							? "Mode produksi. Butir wajib harus hijau sebelum ruang kerja dipakai."
							: "Mode pengembangan. Butir wajib disarankan untuk produksi."}
					</p>
				</div>
				<span
					class="inline-flex items-center gap-1.5 rounded-full px-2.5 py-1 text-xs font-semibold {readiness.ready
						? 'bg-emerald-50 text-emerald-800'
						: 'bg-amber-50 text-amber-900'}"
				>
					<Icon name={readiness.ready ? "check-circle" : "alert"} size={14} />
					{readiness.ready ? "Siap" : "Belum siap"}
				</span>
			</div>
			<ul class="mt-4 space-y-2">
				{#each readiness.checks as check (check.key)}
					<li class="flex items-start gap-3 rounded-lg border border-slate-200 p-3 text-sm">
						<span
							class="mt-0.5 grid size-6 shrink-0 place-items-center rounded-full {check.ok
								? 'bg-emerald-50 text-emerald-700'
								: check.required
									? 'bg-red-50 text-red-700'
									: 'bg-amber-50 text-amber-800'}"
						>
							<Icon name={check.ok ? "check" : "x"} size={14} />
						</span>
						<div class="min-w-0 flex-1">
							<p class="font-medium text-slate-900">
								{check.label}
								<span class="ml-1 text-xs font-normal text-slate-500">
									{check.required ? "wajib" : "disarankan"}
								</span>
							</p>
							{#if !check.ok}
								<p class="mt-1 text-xs text-slate-600">{check.hint}</p>
							{/if}
						</div>
						<span class="text-xs font-medium {check.ok ? 'text-emerald-700' : 'text-red-700'}">
							{check.ok ? "Siap" : "Belum"}
						</span>
					</li>
				{/each}
			</ul>
		</section>
		<VersionUpdateCard />
		<StorageEmailSettingsCard />
		<EdutrenSsoSettingsCard />
		<SecuritySettingsCard />
	{:else if readinessForbidden}
		<Banner tone="info" title="Kesiapan server hanya untuk superadmin">
			<p>Masuk sebagai superadmin untuk melihat daftar periksa konfigurasi server.</p>
		</Banner>
	{:else if readinessError}
		<Banner tone="warning" title="Kesiapan server belum terbaca">
			<p>{readinessError}</p>
		</Banner>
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
								class={controlMonoClass}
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
