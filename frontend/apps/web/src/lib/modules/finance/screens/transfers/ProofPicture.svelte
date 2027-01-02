<script lang="ts">
// The proof of a transfer, read through a link of a few minutes.
import { ErrorState, LoadingState } from "@edutren/ui";
import { onMount } from "svelte";
import { session } from "#lib";

/** Route that gives the link, e.g. `/api/v1/invoicing/transfers/{id}/proof`. */
const { path }: { path: string } = $props();

let link = $state<{ url: string; mime_type: string } | null>(null);
let error = $state<string | null>(null);

async function load() {
	error = null;
	try {
		link = await session.client.api<NonNullable<typeof link>>(path);
	} catch (e) {
		error = e instanceof Error ? e.message : "Bukti transfer gagal dibuka.";
	}
}
onMount(() => void load());
</script>

{#if error}
	<ErrorState message={error} onRetry={() => void load()} />
{:else if !link}
	<LoadingState label="Membuka bukti transfer…" />
{:else}
	<figure class="rounded-lg border border-slate-200 bg-slate-50 p-2">
		{#if link.mime_type.startsWith("image/")}
			<img src={link.url} alt="Bukti transfer" class="mx-auto max-h-80 w-auto max-w-full rounded object-contain" />
		{/if}
		<figcaption class="px-1 py-1.5 text-center text-sm">
			<a href={link.url} target="_blank" rel="noopener" class="font-medium text-teal-800 underline hover:text-teal-950">
				{link.mime_type.startsWith("image/") ? "Buka ukuran penuh" : "Buka bukti transfer (PDF)"}
			</a>
		</figcaption>
	</figure>
{/if}
