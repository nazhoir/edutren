<script lang="ts">
	// Pola QR ilustratif (bukan encoder QR) untuk pratinjau UI tanpa dependensi.
	import { hashString, Rng } from "../core/rng";

	interface Props {
		value: string;
		size?: number;
		label?: string;
	}

	const { value, size = 120, label = "Kode QR" }: Props = $props();
	const N = 25;
	const cells = $derived.by(() => {
		const rng = new Rng(hashString(value));
		const out: [number, number][] = [];
		const finder = (x: number, y: number) => (x < 8 && y < 8) || (x >= N - 8 && y < 8) || (x < 8 && y >= N - 8);
		for (let y = 0; y < N; y++) for (let x = 0; x < N; x++) if (!finder(x, y) && rng.chance(0.48)) out.push([x, y]);
		return out;
	});
	const finders = [
		[0, 0],
		[N - 7, 0],
		[0, N - 7],
	];
</script>

<svg width={size} height={size} viewBox="-2 -2 {N + 4} {N + 4}" role="img" aria-label="{label}: {value}" class="rounded bg-white" shape-rendering="crispEdges">
	<rect x="-2" y="-2" width={N + 4} height={N + 4} fill="#fff" />
	{#each cells as [x, y]}<rect {x} {y} width="1" height="1" fill="#0f172a" />{/each}
	{#each finders as [x, y]}
		<rect x={x} y={y} width="7" height="7" fill="#0f172a" />
		<rect x={(x ?? 0) + 1} y={(y ?? 0) + 1} width="5" height="5" fill="#fff" />
		<rect x={(x ?? 0) + 2} y={(y ?? 0) + 2} width="3" height="3" fill="#0f172a" />
	{/each}
</svg>
