<script lang="ts">
// Module gate: the `/modules/<code>` subtree (home, screens, detail) is only rendered
// when the module is active in this workspace (see `ModuleGate.svelte`).
import { page } from "$app/state";
import ModuleGate from "../../../lib/app/shell/ModuleGate.svelte";

const { children } = $props();
const code = $derived(page.params.code ?? "");
</script>

<ModuleGate {code}>
	{@render children()}
</ModuleGate>
