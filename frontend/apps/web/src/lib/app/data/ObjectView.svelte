<script lang="ts">
// Stored objects as labelled text; the only way the app shows JSON data to people.
import type { PartDef } from "../../shared/core/types";
import Self from "./ObjectView.svelte";
import { describe, type Line } from "./structured";

const {
	value,
	parts = [],
	lines,
}: { value?: unknown; parts?: PartDef[]; lines?: Line[] } = $props();

const shown = $derived(lines ?? describe(value, parts));
</script>

{#if shown.length === 0}
	<span class="text-slate-600">Belum diisi</span>
{:else if shown.length === 1 && shown[0].label === null}
	<span class="break-words whitespace-pre-line">{shown[0].text}</span>
{:else}
	<dl class="space-y-1.5">
		{#each shown as line, index (index)}
			<div>
				{#if line.label !== null}<dt class="inline font-medium text-slate-700">{line.label}:</dt>{/if}
				{#if line.lines}
					<dd class="mt-1 pl-4"><Self lines={line.lines} /></dd>
				{:else}
					<dd class="break-words whitespace-pre-line {line.text.includes('\n') ? '' : 'inline'}">{line.text}</dd>
				{/if}
			</div>
		{/each}
	</dl>
{/if}
