<script lang="ts">
// Report periods belong to the Academic module: the page (and its API calls) is only
// mounted after the module is proven active.
import ModuleGate from "../../lib/app/shell/ModuleGate.svelte";

const { children } = $props();
</script>

<ModuleGate code="academic">
	{@render children()}
</ModuleGate>
