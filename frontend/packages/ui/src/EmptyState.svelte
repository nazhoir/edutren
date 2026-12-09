<script lang="ts">
	interface Props {
		title: string;
		description: string;
		actionLabel?: string;
		onAction?: () => void;
	}

	const { title, description, actionLabel, onAction }: Props = $props();
</script>

<div
	class="flex flex-col items-center justify-center gap-3 rounded-lg border border-dashed border-slate-300 bg-slate-50 p-8 text-center"
>
	<h3 class="text-base font-semibold text-slate-900">{title}</h3>
	<p class="max-w-md text-sm text-slate-600">{description}</p>
	{#if actionLabel && onAction}
		<button
			type="button"
			onclick={onAction}
			class="mt-1 min-h-11 cursor-pointer rounded-md bg-teal-700 px-4 py-2 text-sm font-medium text-white hover:bg-teal-800 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-teal-700"
		>
			{actionLabel}
		</button>
	{/if}
</div>
