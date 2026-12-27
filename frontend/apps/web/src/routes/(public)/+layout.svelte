<script lang="ts">
import PublicShell from "../../lib/app/shell/PublicShell.svelte";

const { data, children } = $props();
</script>

<PublicShell site={data.site}>{@render children()}</PublicShell>
