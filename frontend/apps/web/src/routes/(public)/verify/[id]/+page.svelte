<script lang="ts">
import DocumentCheck from "./DocumentCheck.svelte";
import ReceiptCheck from "./ReceiptCheck.svelte";

const { data } = $props();
</script>

{#if data.receipt}
	<ReceiptCheck receipt={data.receipt} />
{:else if data.doc}
	<DocumentCheck data={{ doc: data.doc, claimed: data.claimed, claimMatches: data.claimMatches }} />
{/if}
