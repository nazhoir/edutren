<script lang="ts">
// The bar at the bottom of every frame: whose workspace this is, and what it runs on.
// 63px plus its border makes 64px, the height of the headers and of the sidebar's user panel.
import PoweredByEdutren from "./PoweredByEdutren.svelte";

const {
	name,
	width = "max-w-7xl",
	class: extra = "",
}: {
	name: string;
	/** The same width as the content above it, so both edges line up. */
	width?: "max-w-7xl" | "max-w-6xl";
	class?: string;
} = $props();
</script>

<footer class="border-t border-slate-200 bg-white print:hidden {extra}">
	<div class="mx-auto flex min-h-[63px] w-full {width} items-center justify-between gap-4 px-4 sm:px-6">
		<p class="min-w-0 truncate text-xs text-slate-600">{name}</p>
		<PoweredByEdutren class="shrink-0" />
	</div>
</footer>
