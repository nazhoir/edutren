<script lang="ts">
	import TeachingModuleDoc from "../../widgets/TeachingModuleDoc.svelte";
	import type { PanelProps } from "./index";

	const { row }: PanelProps = $props();
</script>

<TeachingModuleDoc module={row} />
