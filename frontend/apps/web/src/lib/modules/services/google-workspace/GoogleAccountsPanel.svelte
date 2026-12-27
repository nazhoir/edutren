<script lang="ts">
// The Google accounts of one Edutren user, so an admin resets both passwords on one page.
import { onMount } from "svelte";
import { session } from "#lib";
import { Banner, Button, StatusBadge } from "../../../shared/ui/index";
import { viewHref } from "../../../app/viewSlugs";
import AccountDialog from "./AccountDialog.svelte";
import {
	type Account,
	errorCode,
	errorText,
	gws,
	STATUS_LABEL,
	STATUS_TONE,
} from "./api";

const { userId }: { userId: string } = $props();
const api = gws(session.client);

let rows = $state.raw<Account[] | null>(null);
let hidden = $state(false);
let error = $state<string | null>(null);
let notice = $state<string | null>(null);
let open = $state.raw<Account | null>(null);

async function load() {
	error = null;
	try {
		rows = (await api.accounts({ user_id: userId, limit: "20" })).data;
	} catch (e) {
		// A foundation admin may not see the accounts of an institution that keeps them private.
		if (errorCode(e) === "GWS_PRIVATE") hidden = true;
		else error = errorText(e, "Akun Google gagal dimuat.");
	}
}

onMount(() => void load());
</script>

{#if !hidden}
	<section class="rounded-lg border border-slate-200 bg-white p-4" aria-labelledby="google-accounts">
		<h2 id="google-accounts" class="text-sm font-semibold text-slate-900">Akun Google</h2>
		{#if notice}<div class="mt-3"><Banner tone="success" onDismiss={() => (notice = null)}>{notice}</Banner></div>{/if}
		{#if error}
			<div class="mt-3"><Banner tone="danger">{error}{#snippet actions()}<Button onclick={() => void load()}>Coba lagi</Button>{/snippet}</Banner></div>
		{:else if !rows}
			<p class="mt-3 text-sm text-slate-600" role="status">Memuat akun Google…</p>
		{:else if rows.length === 0}
			<p class="mt-2 text-sm text-slate-600">Belum punya email Google yang dikelola di sini. <a class="font-medium text-teal-800 underline underline-offset-2" href={viewHref("google_workspace", "akun")}>Buat atau tautkan akun</a></p>
		{:else}
			<ul class="mt-2 divide-y divide-slate-200">
				{#each rows as row (row.id)}
					<li class="flex flex-wrap items-center gap-x-4 gap-y-2 py-2.5 text-sm">
						<span class="min-w-0 flex-1 basis-48 break-all font-medium text-slate-900">{row.email}</span>
						<StatusBadge value={row.status} tone={STATUS_TONE[row.status]} label={STATUS_LABEL[row.status]} />
						<Button icon="key" label="Atur ulang kata sandi atau kelola {row.email}" onclick={() => (open = row)}>Kelola akun Google</Button>
					</li>
				{/each}
			</ul>
		{/if}
	</section>
{/if}

{#if open}
	<AccountDialog account={open} canWrite={!session.viewOnly("google_workspace")} onClose={(message) => { open = null; if (message) { notice = message; void load(); } }} />
{/if}
