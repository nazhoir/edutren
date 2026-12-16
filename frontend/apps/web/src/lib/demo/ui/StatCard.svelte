<script lang="ts">
	import type { Tone } from "../core/types";
	import Icon from "./Icon.svelte";

	interface Props {
		label: string;
		value: string;
		hint?: string;
		icon?: string;
		tone?: Tone;
		href?: string;
		trend?: { value: string; up: boolean; good?: boolean };
	}

	const { label, value, hint, icon, tone = "neutral", href, trend }: Props = $props();
	const iconTone: Record<Tone, string> = {
		neutral: "bg-slate-100 text-slate-700",
		info: "bg-sky-50 text-sky-700",
		success: "bg-emerald-50 text-emerald-700",
		warning: "bg-amber-50 text-amber-800",
		danger: "bg-rose-50 text-rose-700",
		accent: "bg-teal-50 text-teal-800",
	};
</script>

<svelte:element this={href ? "a" : "div"} {href} class="block rounded-lg border border-slate-200 bg-white p-4 {href ? 'transition-colors hover:border-teal-300 hover:bg-teal-50/30' : ''}">
	<div class="flex items-start justify-between gap-3">
		<p class="text-sm text-slate-600">{label}</p>
		{#if icon}<span class="grid size-9 place-items-center rounded-md {iconTone[tone]}"><Icon name={icon} size={17} /></span>{/if}
	</div>
	<p class="mt-1 text-2xl font-semibold tracking-tight text-slate-900 tabular-nums">{value}</p>
	{#if hint || trend}
		<p class="mt-1 flex flex-wrap items-center gap-2 text-xs text-slate-500">
			{#if trend}<span class="font-medium {(trend.good ?? trend.up) ? 'text-emerald-700' : 'text-rose-700'}">{trend.up ? "▲" : "▼"} {trend.value}</span>{/if}
			{#if hint}<span>{hint}</span>{/if}
		</p>
	{/if}
</svelte:element>
