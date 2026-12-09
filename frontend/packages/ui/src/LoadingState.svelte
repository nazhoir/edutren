<script lang="ts">
	interface Props {
		label?: string;
	}

	const { label = "Memuat data..." }: Props = $props();
</script>

<div
	class="flex flex-col items-center justify-center gap-3 rounded-lg border border-slate-200 bg-white p-8 text-center"
	role="status"
	aria-live="polite"
>
	<div
		class="h-7 w-7 animate-spin rounded-full border-2 border-slate-300 border-t-teal-700"
		aria-hidden="true"
	></div>
	<p class="text-sm font-medium text-slate-700">{label}</p>
</div>
