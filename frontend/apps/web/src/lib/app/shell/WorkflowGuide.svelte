<script lang="ts">
// The steps of one piece of work, closed until someone needs them.
import { Icon } from "../../shared/ui/index";
import { type Guide, positionOf } from "./workflows";

const { guide }: { guide: Guide } = $props();
/** On the module home the list already has its own heading. */
const onScreen = $derived(guide.steps.some((step) => step.here));
</script>

<details class="group rounded-lg border border-slate-200 bg-white print:hidden">
	<summary class="flex min-h-11 cursor-pointer list-none items-center gap-3 rounded-lg px-4 py-2 text-sm hover:bg-slate-50 [&::-webkit-details-marker]:hidden">
		<span class="min-w-0 flex-1">
			<span class="font-semibold text-slate-900">{onScreen ? "Alur: " : ""}{guide.title}</span>
			<span class="block text-xs text-slate-600 sm:ml-2 sm:inline">{positionOf(guide)}</span>
		</span>
		<Icon name="chevron-right" size={16} class="shrink-0 text-slate-500 group-open:rotate-90" />
	</summary>
	<div class="border-t border-slate-200 px-4 py-4">
		<p class="text-sm text-slate-600">{guide.summary}</p>
		<ol class="mt-3 space-y-4">
			{#each guide.steps as step, i}
				<li class="flex gap-3" aria-current={step.here ? "step" : undefined}>
					<span class="w-5 shrink-0 text-right text-sm font-semibold tabular-nums {step.here ? 'text-teal-800' : 'text-slate-500'}">{i + 1}.</span>
					<div class="min-w-0 max-w-2xl text-sm">
						<p class="font-semibold text-slate-900">
							{step.title}{#if step.here}<span class="ml-2 text-xs font-medium text-teal-800">Layar ini</span>{/if}
						</p>
						<p class="mt-0.5 text-slate-600">{step.text}</p>
						{#if step.note}<p class="mt-0.5 text-xs text-slate-600">{step.note}</p>{/if}
						{#if step.link}
							<a href={step.link.href} class="inline-flex min-h-11 items-center font-medium text-teal-800 underline underline-offset-2 hover:text-teal-900">Buka {step.link.label}</a>
						{/if}
					</div>
				</li>
			{/each}
		</ol>
	</div>
</details>
