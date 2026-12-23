<script lang="ts">
// Shared attribution shown across Edutren web frames. The logo is the link's text.
import Logo from "./Logo.svelte";

const { class: extra = "" }: { class?: string } = $props();
</script>

<p class="flex items-center gap-1 text-xs text-slate-600 {extra}">
	Ditenagai oleh
	<a
		href="https://edutren.com"
		target="_blank"
		rel="noopener noreferrer"
		class="inline-flex min-h-11 items-center rounded px-1 hover:opacity-80"
		title="Buka edutren.com"
	>
		<Logo class="h-5 w-auto" title="Edutren, buka edutren.com" />
	</a>
</p>
