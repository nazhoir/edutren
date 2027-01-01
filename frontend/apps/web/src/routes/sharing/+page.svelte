<script lang="ts">
import { onMount } from "svelte";
import { session } from "#lib";
import { goto } from "$app/navigation";
import { gotoLogin } from "../../lib/app/shell/navigation";
import {
	classificationLabel,
	columnTerm,
	datasetLabel,
	scopeLabel,
	sharingModeLabel,
} from "../../lib/app/shell/terms";
import { controlClass } from "../../lib/shared/ui/form/control";
import {
	Banner,
	Button,
	confirmDialog,
	Dialog,
	EmptyState,
	PageHeader,
} from "../../lib/shared/ui/index";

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
let formOpen = $state(false);
let formError = $state<string | null>(null);

function openForm() {
	datasetId = "";
	mode = "READ";
	maskColumns = [];
	partnerId = partners[0]?.id ?? "";
	formError = null;
	formOpen = true;
}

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
			err instanceof Error ? err.message : "Daftar berbagi data gagal dimuat.";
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
	formError = null;
	notice = null;
	busy = true;
	try {
		await session.client.createSharingPolicy({
			dataset_id: datasetId,
			mode,
			mask_columns: maskColumns,
			grantee_scope_id: isFoundation && partnerId ? partnerId : undefined,
		});
		formOpen = false;
		notice = "Usulan dikirim. Data dibagikan setelah pihak lain menyetujui.";
		await load();
	} catch (err) {
		formError = err instanceof Error ? err.message : "Gagal mengirim usulan.";
	} finally {
		busy = false;
	}
}

async function approve(policy: Policy) {
	busy = true;
	errorMessage = null;
	try {
		await session.client.approveSharingPolicy(policy.id);
		notice = "Berbagi data disetujui.";
		await load();
	} catch (err) {
		errorMessage = err instanceof Error ? err.message : "Gagal menyetujui.";
	} finally {
		busy = false;
	}
}

async function revoke(policy: Policy) {
	if (
		!(await confirmDialog({
			title: `Berhenti berbagi ${datasetLabel(policy.dataset_id)}?`,
			message:
				"Pihak lain langsung kehilangan akses. Untuk berbagi lagi, kirim usulan baru.",
			confirmLabel: "Cabut akses",
		}))
	)
		return;
	busy = true;
	errorMessage = null;
	try {
		await session.client.revokeSharingPolicy(policy.id);
		notice = "Akses dicabut.";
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

<svelte:head>
	<title>Berbagi data | Edutren</title>
</svelte:head>

<PageHeader
	title="Berbagi data"
	description="Berlaku setelah kedua pihak setuju, dan dapat dicabut kapan saja."
	icon="share"
	crumbs={[{ label: "Admin", href: "/" }, { label: "Berbagi data" }]}
>
	{#snippet actions()}
		<Button variant="primary" icon="plus" disabled={loading} onclick={openForm}>Bagikan data</Button>
	{/snippet}
</PageHeader>

<div class="space-y-4">
	{#if errorMessage}<Banner tone="danger" onDismiss={() => (errorMessage = null)}>{errorMessage}</Banner>{/if}
	{#if notice}<Banner tone="success" onDismiss={() => (notice = null)}>{notice}</Banner>{/if}

	{#if loading}
		<p class="text-sm text-slate-600">Memuat…</p>
	{:else if policies.length === 0}
		<EmptyState icon="share" title="Belum ada data yang dibagikan" description="Pilih data milik Anda dan pihak yang boleh memakainya.">
			<Button variant="primary" icon="plus" onclick={openForm}>Bagikan data</Button>
		</EmptyState>
	{:else}
		<div class="space-y-3">
			{#each policies as policy (policy.id)}
				<article class="rounded-lg border border-slate-200 bg-white p-4">
					<div class="flex flex-wrap items-start justify-between gap-3">
						<div>
							<p class="text-sm font-semibold text-slate-900">{datasetLabel(policy.dataset_id)}</p>
							<p class="mt-0.5 text-xs text-slate-500">
								{scopeLabel(policy.owner_scope_type)} ke {scopeLabel(policy.grantee_scope_type)} · {sharingModeLabel(policy.mode)}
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
					<div class="mt-3 flex flex-wrap gap-2 empty:hidden">
						{#if canApprove(policy)}
							<Button size="sm" variant="primary" disabled={busy} onclick={() => approve(policy)}>
								Setujui
							</Button>
						{/if}
						{#if !policy.revoked_at && sideOf(policy)}
							<Button size="sm" variant="danger" disabled={busy} onclick={() => revoke(policy)}>
								Cabut akses
							</Button>
						{/if}
					</div>
				</article>
			{/each}
		</div>
	{/if}
</div>

<Dialog open={formOpen} title="Bagikan data" onClose={() => (formOpen = false)}>
	<form id="sharing-form" class="grid gap-4 sm:grid-cols-2" onsubmit={submitPolicy}>
		{#if formError}<div class="sm:col-span-2"><Banner tone="danger">{formError}</Banner></div>{/if}
		<label class="block text-sm">
			<span class="mb-1 block font-medium text-slate-800">Data yang dibagikan</span>
			<select
				bind:value={datasetId}
				required
			 class={controlClass}
			>
				<option value="">Pilih data</option>
				{#each datasets.filter((item) => item.supported) as dataset (dataset.id)}
					<option value={dataset.id}>{datasetLabel(dataset.id)} ({classificationLabel(dataset.classification)})</option>
				{/each}
			</select>
		</label>
		<label class="block text-sm">
			<span class="mb-1 block font-medium text-slate-800">Cara berbagi</span>
			{#if (selected?.modes ?? ["READ"]).length > 1}
				<select bind:value={mode} class={controlClass}>
					{#each selected?.modes ?? [] as item (item)}
						<option value={item}>{sharingModeLabel(item)}</option>
					{/each}
				</select>
			{:else}
				<span class="block py-2 text-slate-700">{sharingModeLabel(mode)}</span>
			{/if}
		</label>
		{#if isFoundation && partners.length > 0}
			<label class="block text-sm">
				<span class="mb-1 block font-medium text-slate-800">Dibagikan ke</span>
				<select
					bind:value={partnerId}
				 class={controlClass}
				>
					{#each partners as partner (partner.id)}
						<option value={partner.id}>{partner.name}</option>
					{/each}
				</select>
			</label>
		{/if}
		{#if (selected?.maskable ?? []).length > 0}
			<fieldset class="sm:col-span-2">
				<legend class="mb-1 block text-sm font-medium text-slate-800">Samarkan kolom</legend>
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
	</form>
	{#snippet footer()}
		<Button onclick={() => (formOpen = false)}>Batal</Button>
		<Button variant="primary" loading={busy} reason={datasetId ? null : "Pilih data yang dibagikan dulu"} onclick={() => (document.getElementById("sharing-form") as HTMLFormElement | null)?.requestSubmit()}>Kirim usulan</Button>
	{/snippet}
</Dialog>
