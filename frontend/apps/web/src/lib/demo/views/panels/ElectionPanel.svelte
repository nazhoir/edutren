<script lang="ts">
	import ElectionResults from "../../widgets/ElectionResults.svelte";
	import type { PanelProps } from "./index";

	const { row }: PanelProps = $props();
</script>

<ElectionResults election={row} />
