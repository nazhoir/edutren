<script lang="ts">
import { ICONS } from "./icons";
import { MODULE_ICONS } from "./moduleIcons.generated";

interface Props {
	name: string;
	size?: number;
	class?: string;
	strokeWidth?: number;
	label?: string;
}

const {
	name,
	size = 18,
	class: className = "",
	strokeWidth = 1.75,
	label,
}: Props = $props();
// `mod:<code>` draws the Edutren module icon (green line + gold accent).
const moduleArt = $derived(
	name.startsWith("mod:") ? MODULE_ICONS[name.slice(4)] : undefined,
);
const path = $derived(
	ICONS[name.startsWith("mod:") ? "box" : name] ?? ICONS.circle,
);
</script>

<svg
	width={size}
	height={size}
	viewBox="0 0 24 24"
	fill="none"
	stroke="currentColor"
	stroke-width={strokeWidth}
	stroke-linecap="round"
	stroke-linejoin="round"
	class="shrink-0 {className}"
	role={label ? "img" : undefined}
	aria-label={label}
	aria-hidden={label ? undefined : "true"}
>
	{#if moduleArt}
		<!-- Generated from repository assets (moduleIcons.generated.ts), not user content. -->
		{@html moduleArt}
	{:else}
		<path d={path} />
	{/if}
</svg>
