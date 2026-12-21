<script lang="ts">
import { onMount } from "svelte";
import { session } from "#lib";
import { goto } from "$app/navigation";
import { gotoLogin } from "../../lib/app/navigation";
import {
	classificationLabel,
	columnTerm,
	datasetLabel,
	scopeLabel,
	sharingModeLabel,
} from "../../lib/app/terms";
import Banner from "../../lib/shared/ui/Banner.svelte";
import Button from "../../lib/shared/ui/Button.svelte";
import { controlClass } from "../../lib/shared/ui/form/control";
import PageHeader from "../../lib/shared/ui/PageHeader.svelte";

type Dataset = {
	id: string;
	classification: string;
	modes: string[];
	maskable: string[];
	supported: boolean;
};
type Policy = {
	id: string;
	dataset_id: string;
	owner_scope_type: string;
	owner_scope_id: string;
	grantee_scope_type: string;
	grantee_scope_id: string;
	mode: string;
	mask_columns: string[];
	owner_approved_at: string | null;
	grantee_approved_at: string | null;
	revoked_at: string | null;
};

let datasets = $state<Dataset[]>([]);
let policies = $state<Policy[]>([]);
let partners = $state<{ id: string; name: string }[]>([]);
let loading = $state(true);
let busy = $state(false);
let notice = $state<string | null>(null);
let errorMessage = $state<string | null>(null);

let datasetId = $state("");
let mode = $state("READ");
let maskColumns = $state<string[]>([]);
let partnerId = $state("");

const current = $derived(session.activeContext);
const isFoundation = $derived(current?.scope_type === "FOUNDATION");
const currentScopeId = $derived(
	current?.scope_type === "FOUNDATION"
		? current.foundation_id
		: current?.institution_id,
);
const selected = $derived(datasets.find((item) => item.id === datasetId));

// All calls go through the type-safe API client (`session.client`).
async function load() {
	loading = true;
	errorMessage = null;
	try {
		datasets = await session.client.sharingDatasets();
		policies = await session.client.listSharingPolicies();
		if (isFoundation && current?.foundation_id) {
			partners =
				(await session.client.listFoundationInstitutions(
					current.foundation_id,
				)) ?? [];
		}
	} catch (err) {
		errorMessage =
			err instanceof Error ? err.message : "Gagal memuat kebijakan.";
	} finally {
		loading = false;
	}
}

function sideOf(policy: Policy) {
	if (policy.owner_scope_id === currentScopeId) return "owner" as const;
	if (policy.grantee_scope_id === currentScopeId) return "grantee" as const;
	return null;
}

function statusOf(policy: Policy) {
	if (policy.revoked_at) return "Dicabut";
	if (!policy.owner_approved_at) return "Menunggu pemilik data";
	if (!policy.grantee_approved_at) return "Menunggu persetujuan Anda";
	return "Aktif";
}

function canApprove(policy: Policy) {
	const side = sideOf(policy);
	if (!side || policy.revoked_at) return false;
	return side === "owner"
		? !policy.owner_approved_at
		: !policy.grantee_approved_at;
}

async function submitPolicy(event: SubmitEvent) {
	event.preventDefault();
	errorMessage = null;
	notice = null;
	busy = true;
	try {
		await session.client.createSharingPolicy({
			dataset_id: datasetId,
			mode,
			mask_columns: maskColumns,
			grantee_scope_id: isFoundation && partnerId ? partnerId : undefined,
		});
		notice = "Usulan kebijakan dikirim. Menunggu persetujuan pihak lain.";
		await load();
	} catch (err) {
		errorMessage =
			err instanceof Error ? err.message : "Gagal mengusulkan kebijakan.";
	} finally {
		busy = false;
	}
}

async function approve(policy: Policy) {
	busy = true;
	errorMessage = null;
	try {
		await session.client.approveSharingPolicy(policy.id);
		notice = "Kebijakan disetujui.";
		await load();
	} catch (err) {
		errorMessage = err instanceof Error ? err.message : "Gagal menyetujui.";
	} finally {
		busy = false;
	}
}

async function revoke(policy: Policy) {
	busy = true;
	errorMessage = null;
	try {
		await session.client.revokeSharingPolicy(policy.id);
		notice = "Kebijakan dicabut; akses berhenti seketika.";
		await load();
	} catch (err) {
		errorMessage = err instanceof Error ? err.message : "Gagal mencabut.";
	} finally {
		busy = false;
	}
}

onMount(async () => {
	if (!session.hasSession()) {
		await gotoLogin();
		return;
	}
	await load();
});
</script>

<PageHeader
	title="Berbagi data"
	description="Bagikan dataset ke yayasan atau lembaga lain. Kebijakan berlaku setelah kedua pihak menyetujui, dan pemilik data dapat mencabutnya kapan saja."
	icon="share"
/>

{#if errorMessage}
	<div class="mb-4">
		<Banner tone="danger" title="Gagal">{errorMessage}</Banner>
	</div>
{/if}
{#if notice}
	<div class="mb-4">
		<Banner tone="success" title="Berhasil">{notice}</Banner>
	</div>
{/if}

{#if loading}
	<p class="text-sm text-slate-500">Memuat…</p>
{:else}
	<section class="rounded-xl border border-slate-200 bg-white p-5">
		<h2 class="text-sm font-semibold text-slate-900">Usulkan kebijakan</h2>
		<p class="mt-1 text-xs text-slate-500">
			Anda bertindak sebagai pemilik data yang menawarkan akses.
		</p>
		<form class="mt-4 grid gap-3 sm:grid-cols-2" onsubmit={submitPolicy}>
			<label class="block text-sm">
				<span class="mb-1 block font-medium text-slate-800">Dataset</span>
				<select
					bind:value={datasetId}
					required
				 class={controlClass}
				>
					<option value="">Pilih dataset…</option>
					{#each datasets.filter((item) => item.supported) as dataset (dataset.id)}
						<option value={dataset.id}>{datasetLabel(dataset.id)} ({classificationLabel(dataset.classification)})</option>
					{/each}
				</select>
			</label>
			<label class="block text-sm">
				<span class="mb-1 block font-medium text-slate-800">Mode</span>
				<select
					bind:value={mode}
				 class={controlClass}
				>
					{#each selected?.modes ?? ["READ"] as item (item)}
						<option value={item}>{sharingModeLabel(item)}</option>
					{/each}
				</select>
			</label>
			{#if isFoundation && partners.length > 0}
				<label class="block text-sm">
					<span class="mb-1 block font-medium text-slate-800">Lembaga mitra</span>
					<select
						bind:value={partnerId}
					 class={controlClass}
					>
						<option value="">Otomatis (relasi aktif pertama)</option>
						{#each partners as partner (partner.id)}
							<option value={partner.id}>{partner.name}</option>
						{/each}
					</select>
				</label>
			{/if}
			{#if (selected?.maskable ?? []).length > 0}
				<fieldset class="sm:col-span-2">
					<legend class="mb-1 block text-sm font-medium text-slate-800">Masker kolom</legend>
					<div class="flex flex-wrap gap-3">
						{#each selected?.maskable ?? [] as column (column)}
							<label class="flex items-center gap-2 text-sm text-slate-700">
								<input
									type="checkbox"
									value={column}
									bind:group={maskColumns}
									class="size-4 rounded border-slate-300"
								/>
								{columnTerm(column)}
							</label>
						{/each}
					</div>
				</fieldset>
			{/if}
			<div class="sm:col-span-2">
				<Button type="submit" variant="primary" loading={busy} disabled={!datasetId}>
					Kirim usulan
				</Button>
			</div>
		</form>
	</section>

	<section class="mt-6">
		<h2 class="text-sm font-semibold text-slate-900">Kebijakan</h2>
		{#if policies.length === 0}
			<p class="mt-2 text-sm text-slate-500">Belum ada kebijakan berbagi.</p>
		{:else}
			<div class="mt-3 space-y-3">
				{#each policies as policy (policy.id)}
					<article class="rounded-xl border border-slate-200 bg-white p-4">
						<div class="flex flex-wrap items-start justify-between gap-3">
							<div>
								<p class="text-sm font-semibold text-slate-900">{datasetLabel(policy.dataset_id)}</p>
								<p class="mt-0.5 text-xs text-slate-500">
									{scopeLabel(policy.owner_scope_type)} → {scopeLabel(policy.grantee_scope_type)} · {sharingModeLabel(policy.mode)}
									{#if policy.mask_columns.length > 0}
										· disamarkan: {policy.mask_columns.map(columnTerm).join(", ")}
									{/if}
								</p>
							</div>
							<span
								class="rounded-full px-2 py-0.5 text-xs font-medium {policy.revoked_at
									? 'bg-slate-100 text-slate-600'
									: statusOf(policy) === 'Aktif'
										? 'bg-teal-50 text-teal-800'
										: 'bg-amber-50 text-amber-800'}"
							>
								{statusOf(policy)}
							</span>
						</div>
						<div class="mt-3 flex flex-wrap gap-2">
							{#if canApprove(policy)}
								<Button variant="primary" loading={busy} onclick={() => approve(policy)}>
									Setujui
								</Button>
							{/if}
							{#if !policy.revoked_at && sideOf(policy)}
								<Button variant="ghost" loading={busy} onclick={() => revoke(policy)}>
									Cabut
								</Button>
							{/if}
						</div>
					</article>
				{/each}
			</div>
		{/if}
	</section>
{/if}
