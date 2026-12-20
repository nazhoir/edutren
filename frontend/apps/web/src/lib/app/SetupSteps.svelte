<script lang="ts">
import { SETUP_STEPS, setupStepState } from "./setup";

// Indikator langkah wizard penyiapan awal (Fase 5): dipakai di /setup,
// /onboarding, /apps?setup=1, /domain?setup=1, dan /onboarding/complete.
const {
	current,
	skipHref = null,
	skipLabel = "Lewati tahap ini",
}: { current: number; skipHref?: string | null; skipLabel?: string } = $props();

const stateClass = {
	done: "bg-teal-50 text-teal-900",
	current: "bg-teal-700 font-semibold text-white",
	upcoming: "bg-slate-100 text-slate-500",
} as const;
</script>

<div class="mb-5">
	<ol
		class="grid grid-cols-5 gap-1 text-[11px] sm:gap-1.5 sm:text-xs"
		aria-label="Langkah penyiapan"
	>
		{#each SETUP_STEPS as label, index (label)}
			{@const step = index + 1}
			{@const state = setupStepState(step, current)}
			<li
				class="rounded px-1 py-2 text-center leading-tight sm:px-2 {stateClass[state]}"
				aria-current={state === "current" ? "step" : undefined}
			>
				{label}
			</li>
		{/each}
	</ol>
	<div class="mt-2 flex flex-wrap items-center justify-between gap-2 text-xs text-slate-500">
		<span>Langkah {current} dari {SETUP_STEPS.length}</span>
		{#if skipHref}
			<a href={skipHref} class="inline-flex min-h-11 items-center font-medium text-teal-800 hover:underline">
				{skipLabel}
			</a>
		{/if}
	</div>
</div>
