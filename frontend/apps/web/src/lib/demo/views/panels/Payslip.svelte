<script lang="ts">
	import Button from "../../ui/Button.svelte";
	import PayslipDoc from "../../widgets/PayslipDoc.svelte";
	import type { PanelProps } from "./index";

	const { row }: PanelProps = $props();
</script>

<div class="space-y-3">
	<div class="flex justify-end print:hidden"><Button icon="printer" onclick={() => window.print()}>Cetak / PDF</Button></div>
	<PayslipDoc slip={row} />
</div>
