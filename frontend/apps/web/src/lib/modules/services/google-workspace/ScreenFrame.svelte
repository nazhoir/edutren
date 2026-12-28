<script lang="ts">
// What every Google Workspace screen starts with: the title, and why there is nothing to manage yet.
import type { Snippet } from "svelte";
import { onMount } from "svelte";
import { session } from "#lib";
import {
	Banner,
	Button,
	EmptyState,
	PageHeader,
} from "../../../shared/ui/index";
import { viewHref } from "../../../app/viewSlugs";
import { errorText, gws, type Overview } from "./api";

interface Props {
	code: string;
	title: string;
	description: string;
	icon: string;
	actions?: Snippet<[Overview]>;
	children: Snippet<[Overview]>;
	/** The screen works without a connection. */
	always?: boolean;
}

const {
	code,
	title,
	description,
	icon,
	actions: actionsOf,
	children,
	always = false,
}: Props = $props();

const CONNECT_FIRST = {
	foundation: "Hubungkan Google Workspace yayasan dulu untuk membuat dan mengelola akunnya.",
	managed: "Hubungkan Google Workspace lembaga dulu, atau minta yayasan mengizinkan lembaga ini memakai miliknya.",
	standalone: "Hubungkan Google Workspace lembaga dulu untuk membuat dan mengelola akunnya.",
};
const owner = $derived.by(() => {
	const context = session.activeContext;
	if (context?.scope_type === "FOUNDATION") return "foundation";
	return context?.foundation_id ? "managed" : "standalone";
});

let overview = $state.raw<Overview | null>(null);
let error = $state<string | null>(null);

export async function reload() {
	error = null;
	try {
		overview = await gws(session.client).overview();
	} catch (e) {
		error = errorText(e, "Status Google Workspace gagal dimuat.");
	}
}

const ready = $derived(
	overview && overview.details_visible && (always || overview.connection)
		? overview
		: null,
);

onMount(() => void reload());
</script>

<div class="space-y-4">
	<PageHeader {title} {description} {icon}>
		{#snippet actions()}
			{#if ready && actionsOf}{@render actionsOf(ready)}{/if}
		{/snippet}
	</PageHeader>

	{#if error}
		<Banner tone="danger" title="Halaman gagal dimuat">
			{error}
			{#snippet actions()}<Button onclick={() => void reload()}>Coba lagi</Button>{/snippet}
		</Banner>
	{:else if !overview}
		<p class="py-10 text-center text-sm text-slate-600" role="status">Memuat {title.toLowerCase()}…</p>
	{:else if !overview.details_visible}
		<EmptyState
			icon="lock"
			title="Rincian akun hanya untuk admin lembaga"
			description="Lembaga ini belum mengizinkan yayasan melihat rincian akun Google. Ringkasan jumlahnya ada di ruang kerja yayasan."
		/>
	{:else if !ready}
		<EmptyState
			icon="link"
			title="Google Workspace belum terhubung"
			description={CONNECT_FIRST[owner]}
		>
			<Button variant="primary" href={viewHref(code, "koneksi")}>Buka pengaturan koneksi</Button>
		</EmptyState>
	{:else}
		{#if overview.connection?.status === "ERROR"}
			<Banner tone="danger" title="Edutren tidak bisa masuk ke Google Workspace">
				{overview.connection.last_error ?? "Minta admin yayasan memeriksa koneksinya."}
				{#snippet actions()}
					{#if overview?.connection?.owner === "OWN"}<Button href={viewHref(code, "koneksi")}>Periksa koneksi</Button>{/if}
				{/snippet}
			</Banner>
		{/if}
		{@render children(ready)}
	{/if}
</div>
