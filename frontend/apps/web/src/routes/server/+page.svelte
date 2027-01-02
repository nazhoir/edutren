<script lang="ts">
import { EdutrenApiError, type ReadinessDto } from "@edutren/api-client";
import { ErrorState, LoadingState } from "@edutren/ui";
import { onMount } from "svelte";
import { session } from "#lib";
import { goto } from "$app/navigation";
import { gotoLogin } from "../../lib/app/shell/navigation";
import EdutrenSsoSettingsCard from "../../lib/app/settings/EdutrenSsoSettingsCard.svelte";
import {
	RESTARTED,
	RESTART_SLOW,
	restartAndWait,
} from "../../lib/app/settings/restartService";
import SecuritySettingsCard from "../../lib/app/settings/SecuritySettingsCard.svelte";
import StorageEmailSettingsCard from "../../lib/app/settings/StorageEmailSettingsCard.svelte";
import VersionUpdateCard from "../../lib/app/settings/VersionUpdateCard.svelte";
import { controlClass, controlMonoClass } from "../../lib/shared/ui/form/control";
import {
	Banner,
	Button,
	confirmDialog,
	Icon,
	PageHeader,
	Tabs,
} from "../../lib/shared/ui/index";

// base_url is left as a string so it can be bound straight to the input.
type PlacementRow = { service: string; name: string; base_url: string };

const TABS = [
	{ key: "readiness", label: "Kesiapan" },
	{ key: "version", label: "Versi & pembaruan" },
	{ key: "storage", label: "Penyimpanan & email" },
	{ key: "signin", label: "Masuk & keamanan" },
	{ key: "placement", label: "Penempatan modul" },
];
let tab = $state("readiness");
let moduleSearch = $state("");
const shownPlacements = $derived.by(() => {
	const needle = moduleSearch.trim().toLowerCase();
	return needle
		? placements.filter((item) => `${item.name} ${item.service}`.toLowerCase().includes(needle))
		: placements;
});

let placements = $state<PlacementRow[]>([]);
let loading = $state(true);
let saving = $state(false);
let restartBusy = $state(false);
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
		await session.client.updateModulePlacements({
			placements: placements.map((item) => ({
				service: item.service,
				base_url: item.base_url?.trim() || null,
			})),
		});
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
	const sure = await confirmDialog({
		title: "Mulai ulang layanan?",
		message:
			"Edutren tidak bisa dibuka sekitar 10 detik. Jangan lakukan saat ujian berlangsung atau kasir sedang melayani.",
		confirmLabel: "Mulai ulang",
	});
	if (!sure) return;
	notice = null;
	restartBusy = true;
	errorMessage = null;
	try {
		const back = await restartAndWait(session.client);
		if (back) {
			await load();
			notice = RESTARTED;
		} else errorMessage = RESTART_SLOW;
	} catch (err) {
		errorMessage =
			err instanceof EdutrenApiError
				? err.message
				: "Gagal memulai ulang layanan.";
	} finally {
		restartBusy = false;
	}
}

onMount(() => {
	void load();
});
</script>

<svelte:head>
	<title>Server | Edutren</title>
</svelte:head>

<div class="space-y-4">
	<PageHeader
		title="Server"
		description="Kesiapan, pembaruan, dan pengaturan teknis instalasi ini."
		icon="server"
		crumbs={[{ label: "Admin", href: "/" }, { label: "Server" }]}
	/>

	{#if errorMessage}
		<ErrorState message={errorMessage} onRetry={load} />
	{/if}

	{#if notice}<Banner tone="success" onDismiss={() => (notice = null)}>{notice}</Banner>{/if}

	{#if readiness}<Tabs tabs={TABS} active={tab} onChange={(key) => (tab = key)} label="Bagian pengaturan server" />{/if}

	{#if readiness}
		<section hidden={tab !== "readiness"} class="rounded-lg border border-slate-200 bg-white p-5" aria-labelledby="readiness-title">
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
								<p class="mt-1 text-xs break-words text-slate-600">{check.hint}</p>
							{/if}
						</div>
						<span class="text-xs font-medium {check.ok ? 'text-emerald-700' : 'text-red-700'}">
							{check.ok ? "Siap" : "Belum"}
						</span>
					</li>
				{/each}
			</ul>
			{#if readiness.restartable}
				<div class="mt-4 flex flex-wrap items-center justify-between gap-3 border-t border-slate-100 pt-4">
					<p class="min-w-0 flex-1 basis-60 text-sm text-slate-600">
						{restartBusy
							? "Layanan sedang dimulai ulang. Halaman ini tersambung kembali sendiri."
							: "Pengaturan di berkas server baru terbaca setelah layanan dimulai ulang."}
					</p>
					<Button loading={restartBusy} icon="refresh" onclick={() => void restartService()}>Mulai ulang layanan</Button>
				</div>
			{/if}
		</section>
		<!-- Hidden instead of unmounted, so typed settings survive a look at another tab. -->
		<div hidden={tab !== "version"}><VersionUpdateCard /></div>
		<div hidden={tab !== "storage"}><StorageEmailSettingsCard /></div>
		<div hidden={tab !== "signin"} class="space-y-4">
			<EdutrenSsoSettingsCard />
			<SecuritySettingsCard />
		</div>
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
		<LoadingState label="Memuat pengaturan server…" />
	{:else if !readiness || tab === "placement"}
		<form onsubmit={handleSubmit} class="rounded-lg border border-slate-200 bg-white">
			<div class="flex flex-wrap items-center gap-3 border-b border-slate-200 p-5">
				<div class="min-w-0 flex-1 basis-72">
					<h2 class="text-sm font-semibold text-slate-900">Penempatan modul</h2>
					<p class="mt-1 text-sm text-slate-600">
						Kosongkan bila modul berjalan di server ini. Isi alamat, misalnya <code>https://node2.sekolah.sch.id</code>, bila berjalan di server lain.
					</p>
				</div>
				<input type="search" class="{controlClass} sm:w-60" aria-label="Cari modul" placeholder="Cari modul…" bind:value={moduleSearch} />
			</div>
			<ul class="divide-y divide-slate-100 px-5">
				{#each shownPlacements as item (item.service)}
					<li class="grid gap-2 py-2.5 sm:grid-cols-[16rem_1fr] sm:items-center">
						<label for={`service-${item.service}`} class="block text-sm font-medium text-slate-800">
							{item.name}
							<span class="block font-mono text-xs font-normal text-slate-600">{item.service}</span>
						</label>
						<input id={`service-${item.service}`} type="url" bind:value={item.base_url} placeholder="Server ini" class={controlMonoClass} />
					</li>
				{:else}
					<li class="py-6 text-center text-sm text-slate-600">Modul tidak ditemukan.</li>
				{/each}
			</ul>
			<div class="sticky bottom-0 flex justify-end rounded-b-lg border-t border-slate-200 bg-slate-50 px-5 py-3">
				<Button type="submit" variant="primary" icon="save" loading={saving}>Simpan penempatan</Button>
			</div>
		</form>
	{/if}
</div>
