<script lang="ts">
	import { demo } from "../state/demo.svelte";
	import Icon from "./Icon.svelte";
	import { ICON_FOR, PANEL } from "./tone";
</script>

<div class="pointer-events-none fixed inset-x-0 bottom-20 z-[60] flex flex-col items-center gap-2 px-4 sm:bottom-6 sm:right-6 sm:left-auto sm:items-end" aria-live="polite" aria-relevant="additions">
	{#each demo.toasts as toast (toast.id)}
		<div class="pointer-events-auto flex w-full max-w-sm items-start gap-3 rounded-lg border p-3 text-sm shadow-lg {PANEL[toast.tone]}" role={toast.tone === "danger" ? "alert" : "status"}>
			<Icon name={ICON_FOR[toast.tone]} size={18} class="mt-0.5" />
			<div class="min-w-0 flex-1">
				<p class="font-semibold">{toast.title}</p>
				{#if toast.detail}<p class="mt-0.5 break-words opacity-90">{toast.detail}</p>{/if}
			</div>
			<button type="button" class="grid size-7 place-items-center rounded hover:bg-black/5" aria-label="Tutup notifikasi" onclick={() => demo.dismiss(toast.id)}><Icon name="x" size={15} /></button>
		</div>
	{/each}
</div>
