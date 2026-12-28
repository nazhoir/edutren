<script lang="ts">
// One page block on the public site; everything is shown as text or an image, never as HTML.
import { blockImages, type PublicBlock } from "../../../public";

const { block }: { block: PublicBlock } = $props();

const title = $derived(
	typeof block.content.title === "string" ? block.content.title.trim() : "",
);
const shown = $derived(blockImages(block));
</script>

{#if title || shown.text || shown.images.length}
	<div class="space-y-2">
		{#if title}<h3 class="text-lg font-semibold text-slate-900">{title}</h3>{/if}
		{#if shown.images.length}
			<div class={shown.images.length > 1 ? "grid gap-3 sm:grid-cols-2" : ""}>
				{#each shown.images as source, index (index)}
					<img src={source} alt={title ? (shown.images.length > 1 ? `${title}, gambar ${index + 1}` : title) : ""} loading="lazy" class="aspect-video w-full rounded-lg bg-slate-100 object-contain" />
				{/each}
			</div>
		{/if}
		{#if shown.text}<p class="text-base leading-relaxed whitespace-pre-wrap text-slate-700">{shown.text}</p>{/if}
	</div>
{/if}
