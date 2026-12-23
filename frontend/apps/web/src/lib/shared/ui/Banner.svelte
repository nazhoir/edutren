<script lang="ts">
import type { Snippet } from "svelte";
import type { Tone } from "../core/types";
import Icon from "./Icon.svelte";
import { ICON_FOR, PANEL } from "./tone";

interface Props {
	tone?: Tone;
	title?: string;
	icon?: string;
	children?: Snippet;
	actions?: Snippet;
	onDismiss?: () => void;
}

const {
	tone = "info",
	title,
	icon,
	children,
	actions,
	onDismiss,
}: Props = $props();
</script>

<div class="flex gap-3 rounded-lg border p-3 text-sm {PANEL[tone]}" role={tone === "danger" || tone === "warning" ? "alert" : "status"}>
	<Icon name={icon ?? ICON_FOR[tone]} size={18} class="mt-0.5" />
	<div class="min-w-0 flex-1">
		{#if title}<p class="font-semibold">{title}</p>{/if}
		{#if children}<div class={title ? "mt-0.5" : ""}>{@render children()}</div>{/if}
		{#if actions}<div class="mt-2 flex flex-wrap gap-2">{@render actions()}</div>{/if}
	</div>
	{#if onDismiss}
		<button type="button" class="-my-1.5 grid size-8 shrink-0 cursor-pointer place-items-center rounded hover:bg-black/5" aria-label="Tutup pemberitahuan" onclick={onDismiss}><Icon name="x" size={16} /></button>
	{/if}
</div>
