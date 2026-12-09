<script lang="ts">
	interface Props {
		title?: string;
		message: string;
		onRetry?: () => void;
	}

	const {
		title = "Gagal Memuat Data",
		message,
		onRetry,
	}: Props = $props();
</script>

<div
	class="flex flex-col items-start gap-3 rounded-lg border border-rose-200 bg-rose-50 p-5"
	role="alert"
>
	<div>
		<h3 class="text-sm font-semibold text-rose-900">{title}</h3>
		<p class="mt-1 text-sm text-rose-800">{message}</p>
	</div>
	{#if onRetry}
		<button
			type="button"
			onclick={onRetry}
			class="min-h-11 cursor-pointer rounded-md border border-rose-300 bg-white px-4 py-2 text-sm font-medium text-rose-800 hover:bg-rose-100 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-rose-700"
		>
			Coba Lagi
		</button>
	{/if}
</div>
