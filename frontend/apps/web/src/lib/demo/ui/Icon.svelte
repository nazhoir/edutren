<script lang="ts">
	import { ICONS } from "./icons";

	interface Props {
		name: string;
		size?: number;
		class?: string;
		strokeWidth?: number;
		label?: string;
	}

	const { name, size = 18, class: className = "", strokeWidth = 1.75, label }: Props = $props();
	const path = $derived(ICONS[name] ?? ICONS.circle);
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
	<path d={path} />
</svg>
