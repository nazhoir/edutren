<script lang="ts">
	interface Props {
		values: number[];
		label: string;
		width?: number;
		height?: number;
	}

	const { values, label, width = 160, height = 40 }: Props = $props();
	const points = $derived.by(() => {
		if (values.length < 2) return "";
		const min = Math.min(...values);
		const max = Math.max(...values);
		const span = max - min || 1;
		return values.map((v, i) => `${(i / (values.length - 1)) * width},${height - 4 - ((v - min) / span) * (height - 8)}`).join(" ");
	});
</script>

<svg {width} {height} viewBox="0 0 {width} {height}" role="img" aria-label={label} class="overflow-visible">
	<polyline points={points} fill="none" stroke="#0f766e" stroke-width="2" stroke-linejoin="round" stroke-linecap="round" />
</svg>
