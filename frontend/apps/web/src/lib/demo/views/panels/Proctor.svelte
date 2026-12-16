<script lang="ts">
	import ProctorBoard from "../../widgets/ProctorBoard.svelte";
	import type { PanelProps } from "./index";

	const { row }: PanelProps = $props();
</script>

<ProctorBoard session={row} />
