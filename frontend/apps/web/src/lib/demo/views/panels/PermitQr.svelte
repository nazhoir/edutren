<script lang="ts">
	import PermitCard from "../../widgets/PermitCard.svelte";
	import type { PanelProps } from "./index";

	const { row }: PanelProps = $props();
</script>

<PermitCard permit={row} />
