<script lang="ts">
	import { enumLabel, toneOf } from "../core/labels";
	import type { Tone } from "../core/types";
	import { BADGE, DOT } from "./tone";

	interface Props {
		value: unknown;
		tone?: Tone;
		label?: string;
		size?: "sm" | "md";
	}

	const { value, tone, label, size = "sm" }: Props = $props();
	const t = $derived(tone ?? toneOf(value));
	const text = $derived(label ?? enumLabel(value));
</script>

<span class="inline-flex items-center gap-1.5 whitespace-nowrap rounded-full font-medium ring-1 ring-inset {BADGE[t]} {size === 'sm' ? 'px-2 py-0.5 text-xs' : 'px-2.5 py-1 text-sm'}">
	<span class="size-1.5 rounded-full {DOT[t]}" aria-hidden="true"></span>
	{text}
</span>
