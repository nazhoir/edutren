<script lang="ts">
// Shared subtle attribution shown across Edutren web frames.
const { class: extra = "" }: { class?: string } = $props();
</script>

<p class="text-xs text-slate-500 {extra}">
	Ditenagai oleh
	<a
		href="https://edutren.com"
		target="_blank"
		rel="noopener noreferrer"
		class="font-medium text-teal-800 hover:underline"
	>
		Edutren - edutren.com
	</a>
</p>
