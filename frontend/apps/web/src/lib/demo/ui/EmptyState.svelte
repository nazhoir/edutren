<script lang="ts">
	import type { Snippet } from "svelte";
	import Icon from "./Icon.svelte";

	interface Props {
		icon?: string;
		title: string;
		description: string;
		children?: Snippet;
		compact?: boolean;
	}

	const { icon = "inbox", title, description, children, compact = false }: Props = $props();
</script>

<div class="flex flex-col items-center justify-center gap-3 rounded-lg border border-dashed border-slate-300 bg-white text-center {compact ? 'p-6' : 'px-6 py-12'}">
	<span class="grid size-12 place-items-center rounded-full bg-slate-100 text-slate-500"><Icon name={icon} size={22} /></span>
	<div>
		<h3 class="text-base font-semibold text-slate-900">{title}</h3>
		<p class="mx-auto mt-1 max-w-md text-sm text-slate-600">{description}</p>
	</div>
	{#if children}<div class="mt-1 flex flex-wrap justify-center gap-2">{@render children()}</div>{/if}
</div>
