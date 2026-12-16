<script lang="ts">
	// T-270/T-272: kebijakan fitur aplikasi mobile dan kanal OTA per merek.
	// Perubahan berlaku pada sinkron aplikasi berikutnya, tanpa rilis toko.
	import { onMount } from "svelte";
	import { goto } from "$app/navigation";
	import Banner from "../../lib/demo/ui/Banner.svelte";
	import Button from "../../lib/demo/ui/Button.svelte";
	import EmptyState from "../../lib/demo/ui/EmptyState.svelte";
	import PageHeader from "../../lib/demo/ui/PageHeader.svelte";
	import { session } from "#lib";

	type Policy = {
		id: string;
		brand_slug: string | null;
		module_code: string | null;
		feature_code: string;
		role_code: string | null;
		enabled: boolean;
		min_app_version: string | null;
		rollout_percent: number;
		channel: string;
	};

	type Channel = {
		id: string;
		brand_slug: string;
		platform: string;
		channel: string;
		runtime_version: string;
		min_app_version: string | null;
		rollout_percent: number;
		is_active: boolean;
		release_notes: string | null;
	};

	const FEATURES: [string, string][] = [
		["absen", "Presensi GPS"],
		["expenses", "Klaim nota"],
		["approvals", "Persetujuan"],
		["sign", "Tanda tangan dokumen"],
		["ecard", "Kartu digital"],
		["ecard.tap", "Tap kartu (NFC)"],
		["wallet", "Dompet"],
		["operasional", "Operasional batch"],
	];

	let policies = $state<Policy[]>([]);
	let channels = $state<Channel[]>([]);
	let loading = $state(true);
	let error = $state<string | null>(null);
	let notice = $state<string | null>(null);
	let busy = $state(false);

	let feature = $state("absen");
	let brand = $state("");
	let enabled = $state(true);
	let rollout = $state(100);
	let minVersion = $state("");
	let channel = $state("production");

	let otaBrand = $state("");
	let otaPlatform = $state("android");
	let otaChannel = $state("production");
	let otaRuntime = $state("");
	let otaMinVersion = $state("");
	let otaRollout = $state(100);
	let otaActive = $state(true);
	let otaNotes = $state("");

	function featureLabel(code: string) {
		return FEATURES.find(([key]) => key === code)?.[1] ?? code;
	}

	async function load() {
		if (!session.hasSession()) {
			await goto("/login");
			return;
		}
		loading = true;
		error = null;
		try {
			const [policyRes, channelRes] = await Promise.all([
				fetch("/api/v1/mobile/feature-policies", { credentials: "same-origin" }),
				fetch("/api/v1/mobile/ota-channels", { credentials: "same-origin" }),
			]);
			if (!policyRes.ok || !channelRes.ok) throw new Error("Gagal memuat kebijakan aplikasi.");
			policies = (await policyRes.json()).data ?? [];
			channels = (await channelRes.json()).data ?? [];
		} catch (e) {
			error = e instanceof Error ? e.message : "Gagal memuat kebijakan aplikasi.";
		} finally {
			loading = false;
		}
	}

	async function savePolicy() {
		busy = true;
		error = null;
		notice = null;
		try {
			const res = await fetch("/api/v1/mobile/feature-policies", {
				method: "PUT",
				credentials: "same-origin",
				headers: { "content-type": "application/json" },
				body: JSON.stringify({
					feature_code: feature,
					brand_slug: brand.trim() || null,
					enabled,
					rollout_percent: rollout,
					min_app_version: minVersion.trim() || null,
					channel,
				}),
			});
			const json = await res.json();
			if (!res.ok) throw new Error(json?.error?.message ?? "Gagal menyimpan kebijakan.");
			notice = `Kebijakan ${featureLabel(feature)} disimpan; berlaku pada sinkron berikutnya.`;
			await load();
		} catch (e) {
			error = e instanceof Error ? e.message : "Gagal menyimpan kebijakan.";
		} finally {
			busy = false;
		}
	}

	async function removePolicy(id: string) {
		busy = true;
		error = null;
		try {
			const res = await fetch(`/api/v1/mobile/feature-policies/${id}`, {
				method: "DELETE",
				credentials: "same-origin",
			});
			if (!res.ok) throw new Error("Gagal menarik kebijakan.");
			notice = "Kebijakan ditarik; fitur kembali ke pengaturan bawaan.";
			await load();
		} catch (e) {
			error = e instanceof Error ? e.message : "Gagal menarik kebijakan.";
		} finally {
			busy = false;
		}
	}

	async function saveChannel() {
		busy = true;
		error = null;
		notice = null;
		try {
			const res = await fetch("/api/v1/mobile/ota-channels", {
				method: "PUT",
				credentials: "same-origin",
				headers: { "content-type": "application/json" },
				body: JSON.stringify({
					brand_slug: otaBrand.trim(),
					platform: otaPlatform,
					channel: otaChannel,
					runtime_version: otaRuntime.trim(),
					min_app_version: otaMinVersion.trim() || null,
					rollout_percent: otaRollout,
					is_active: otaActive,
					release_notes: otaNotes.trim() || null,
				}),
			});
			const json = await res.json();
			if (!res.ok) throw new Error(json?.error?.message ?? "Gagal menyimpan kanal.");
			notice = "Kanal OTA disimpan.";
			await load();
		} catch (e) {
			error = e instanceof Error ? e.message : "Gagal menyimpan kanal.";
		} finally {
			busy = false;
		}
	}

	async function removeChannel(id: string) {
		busy = true;
		error = null;
		try {
			const res = await fetch(`/api/v1/mobile/ota-channels/${id}`, {
				method: "DELETE",
				credentials: "same-origin",
			});
			if (!res.ok) throw new Error("Gagal menghapus kanal.");
			notice = "Kanal OTA dihapus.";
			await load();
		} catch (e) {
			error = e instanceof Error ? e.message : "Gagal menghapus kanal.";
		} finally {
			busy = false;
		}
	}

	onMount(() => {
		void load();
	});
</script>

<svelte:head>
	<title>Aplikasi mobile · Postren</title>
</svelte:head>

<PageHeader
	title="Aplikasi mobile"
	description="Matikan fitur per merek, atur versi minimum, dan kendalikan kanal pembaruan. Perubahan berlaku pada sinkron berikutnya tanpa rilis toko."
	icon="smartphone"
	crumbs={[{ label: "Admin", href: "/" }, { label: "Aplikasi mobile" }]}
/>

{#if notice}
	<div class="mb-4"><Banner tone="success">{notice}</Banner></div>
{/if}
{#if error}
	<div class="mb-4"><Banner tone="danger">{error}</Banner></div>
{/if}

<section class="mb-6 rounded-lg border border-slate-200 bg-white p-4">
	<h2 class="text-sm font-semibold text-slate-900">Kebijakan fitur</h2>
	<p class="mt-1 text-xs text-slate-500">
		Kosongkan merek agar berlaku untuk semua merek. Rollout membatasi fitur ke sebagian perangkat;
		0% berarti belum dirilis.
	</p>
	<div class="mt-3 grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
		<label class="text-xs font-medium text-slate-700">
			Fitur
			<select bind:value={feature} class="mt-1 block w-full rounded-md border border-slate-300 px-2 py-1.5 text-sm">
				{#each FEATURES as [code, label] (code)}
					<option value={code}>{label}</option>
				{/each}
			</select>
		</label>
		<label class="text-xs font-medium text-slate-700">
			Merek (slug)
			<input bind:value={brand} placeholder="semua merek" class="mt-1 block w-full rounded-md border border-slate-300 px-2 py-1.5 text-sm" />
		</label>
		<label class="text-xs font-medium text-slate-700">
			Versi aplikasi minimum
			<input bind:value={minVersion} placeholder="mis. 2.0.0" class="mt-1 block w-full rounded-md border border-slate-300 px-2 py-1.5 text-sm" />
		</label>
		<label class="text-xs font-medium text-slate-700">
			Rollout (%)
			<input type="number" min="0" max="100" bind:value={rollout} class="mt-1 block w-full rounded-md border border-slate-300 px-2 py-1.5 text-sm" />
		</label>
		<label class="text-xs font-medium text-slate-700">
			Kanal
			<select bind:value={channel} class="mt-1 block w-full rounded-md border border-slate-300 px-2 py-1.5 text-sm">
				<option value="production">Production</option>
				<option value="preview">Preview</option>
				<option value="development">Development</option>
			</select>
		</label>
		<label class="flex items-end gap-2 pb-1 text-xs font-medium text-slate-700">
			<input type="checkbox" bind:checked={enabled} class="size-4 accent-teal-700" />
			Fitur aktif
		</label>
	</div>
	<div class="mt-3">
		<Button variant="primary" icon="check" disabled={busy} onclick={() => void savePolicy()}>Simpan kebijakan</Button>
	</div>

	{#if loading}
		<p class="py-8 text-center text-sm text-slate-500">Memuat kebijakan…</p>
	{:else if policies.length === 0}
		<div class="mt-4">
			<EmptyState icon="smartphone" title="Belum ada kebijakan khusus" description="Semua fitur mengikuti modul yang terpasang dan kapabilitas perangkat." />
		</div>
	{:else}
		<div class="mt-4 overflow-x-auto rounded-lg border border-slate-200">
			<table class="w-full min-w-[720px] text-sm">
				<thead class="bg-slate-50 text-left text-xs font-semibold text-slate-600 uppercase">
					<tr>
						<th class="px-3 py-2">Fitur</th>
						<th class="px-3 py-2">Merek</th>
						<th class="px-3 py-2">Modul</th>
						<th class="px-3 py-2">Aktif</th>
						<th class="px-3 py-2">Rollout</th>
						<th class="px-3 py-2">Min. versi</th>
						<th class="px-3 py-2 text-right"><span class="sr-only">Aksi</span></th>
					</tr>
				</thead>
				<tbody class="divide-y divide-slate-100">
					{#each policies as policy (policy.id)}
						<tr>
							<td class="px-3 py-2 font-medium text-slate-900">{featureLabel(policy.feature_code)}</td>
							<td class="px-3 py-2 text-xs text-slate-600">{policy.brand_slug ?? "Semua merek"}</td>
							<td class="px-3 py-2 text-xs text-slate-600">{policy.module_code ?? "Semua modul"}</td>
							<td class="px-3 py-2 text-xs">{policy.enabled ? "Aktif" : "Nonaktif"}</td>
							<td class="px-3 py-2 text-xs">{policy.rollout_percent}%</td>
							<td class="px-3 py-2 text-xs">{policy.min_app_version ?? "—"}</td>
							<td class="px-3 py-2 text-right">
								<Button size="sm" variant="ghost" icon="trash" disabled={busy} onclick={() => void removePolicy(policy.id)}>Tarik</Button>
							</td>
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
	{/if}
</section>

<section class="rounded-lg border border-slate-200 bg-white p-4">
	<h2 class="text-sm font-semibold text-slate-900">Kanal pembaruan (OTA)</h2>
	<p class="mt-1 text-xs text-slate-500">
		Runtime version naik saat modul native berubah. Mematikan kanal menarik pembaruan (rollback)
		tanpa menghapus riwayat.
	</p>
	<div class="mt-3 grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
		<label class="text-xs font-medium text-slate-700">
			Merek (slug)
			<input bind:value={otaBrand} class="mt-1 block w-full rounded-md border border-slate-300 px-2 py-1.5 text-sm" />
		</label>
		<label class="text-xs font-medium text-slate-700">
			Platform
			<select bind:value={otaPlatform} class="mt-1 block w-full rounded-md border border-slate-300 px-2 py-1.5 text-sm">
				<option value="android">Android</option>
				<option value="ios">iOS</option>
			</select>
		</label>
		<label class="text-xs font-medium text-slate-700">
			Kanal
			<select bind:value={otaChannel} class="mt-1 block w-full rounded-md border border-slate-300 px-2 py-1.5 text-sm">
				<option value="production">Production</option>
				<option value="preview">Preview</option>
				<option value="development">Development</option>
			</select>
		</label>
		<label class="text-xs font-medium text-slate-700">
			Runtime version
			<input bind:value={otaRuntime} placeholder="mis. 1.0.0" class="mt-1 block w-full rounded-md border border-slate-300 px-2 py-1.5 text-sm" />
		</label>
		<label class="text-xs font-medium text-slate-700">
			Versi aplikasi minimum
			<input bind:value={otaMinVersion} class="mt-1 block w-full rounded-md border border-slate-300 px-2 py-1.5 text-sm" />
		</label>
		<label class="text-xs font-medium text-slate-700">
			Rollout (%)
			<input type="number" min="0" max="100" bind:value={otaRollout} class="mt-1 block w-full rounded-md border border-slate-300 px-2 py-1.5 text-sm" />
		</label>
		<label class="text-xs font-medium text-slate-700">
			Catatan rilis
			<input bind:value={otaNotes} class="mt-1 block w-full rounded-md border border-slate-300 px-2 py-1.5 text-sm" />
		</label>
		<label class="flex items-end gap-2 pb-1 text-xs font-medium text-slate-700">
			<input type="checkbox" bind:checked={otaActive} class="size-4 accent-teal-700" />
			Kanal aktif
		</label>
	</div>
	<div class="mt-3">
		<Button variant="primary" icon="check" disabled={busy} onclick={() => void saveChannel()}>Simpan kanal</Button>
	</div>

	{#if channels.length > 0}
		<div class="mt-4 overflow-x-auto rounded-lg border border-slate-200">
			<table class="w-full min-w-[640px] text-sm">
				<thead class="bg-slate-50 text-left text-xs font-semibold text-slate-600 uppercase">
					<tr>
						<th class="px-3 py-2">Merek</th>
						<th class="px-3 py-2">Platform</th>
						<th class="px-3 py-2">Kanal</th>
						<th class="px-3 py-2">Runtime</th>
						<th class="px-3 py-2">Rollout</th>
						<th class="px-3 py-2">Status</th>
						<th class="px-3 py-2 text-right"><span class="sr-only">Aksi</span></th>
					</tr>
				</thead>
				<tbody class="divide-y divide-slate-100">
					{#each channels as item (item.id)}
						<tr>
							<td class="px-3 py-2 font-medium text-slate-900">{item.brand_slug}</td>
							<td class="px-3 py-2 text-xs uppercase text-slate-600">{item.platform}</td>
							<td class="px-3 py-2 text-xs text-slate-600">{item.channel}</td>
							<td class="px-3 py-2 text-xs">{item.runtime_version}</td>
							<td class="px-3 py-2 text-xs">{item.rollout_percent}%</td>
							<td class="px-3 py-2 text-xs">{item.is_active ? "Aktif" : "Ditarik"}</td>
							<td class="px-3 py-2 text-right">
								<Button size="sm" variant="ghost" icon="trash" disabled={busy} onclick={() => void removeChannel(item.id)}>Hapus</Button>
							</td>
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
	{/if}
</section>
