<script lang="ts">
	import type { Tone } from "../core/types";
	import { BAR } from "./tone";

	interface Props {
		value: number;
		max?: number;
		tone?: Tone;
		label?: string;
		showValue?: boolean;
	}

	const { value, max = 100, tone = "accent", label, showValue = false }: Props = $props();
	const pct = $derived(Math.max(0, Math.min(100, max ? (value / max) * 100 : 0)));
</script>

<div>
	{#if label || showValue}
		<div class="mb-1 flex justify-between text-xs text-slate-600">
			<span>{label}</span>
			{#if showValue}<span class="tabular-nums">{Math.round(pct)}%</span>{/if}
		</div>
	{/if}
	<div class="h-2 overflow-hidden rounded-full bg-slate-100" role="progressbar" aria-valuemin={0} aria-valuemax={max} aria-valuenow={value} aria-label={label ?? "Progres"}>
		<div class="h-full rounded-full {BAR[tone]}" style="width: {pct}%"></div>
	</div>
</div>
