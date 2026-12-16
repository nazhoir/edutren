<script lang="ts">
	import { db } from "../../data/db.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import ReportCardDoc from "../../widgets/ReportCardDoc.svelte";
	import type { PanelProps } from "./index";

	const { row }: PanelProps = $props();
	const dispensation = $derived(db.first("rpt_dispensations", (d) => d.card_id === row.id));
</script>

<div class="space-y-3">
	{#if dispensation}<Banner tone="warning" title="Dispensasi">{dispensation.reason}</Banner>{/if}
	<div class="flex justify-end print:hidden"><Button icon="printer" onclick={() => window.print()}>Cetak / PDF</Button></div>
	<ReportCardDoc card={row} />
</div>
