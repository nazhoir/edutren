<script lang="ts">
// Screen gate for the list, the record page, and the import of `/modules/<code>/<view>`.
import { page } from "$app/state";
import GuideScope from "../../../../lib/app/GuideScope.svelte";
import ViewGate from "../../../../lib/app/ViewGate.svelte";

const { children } = $props();
</script>

<ViewGate code={page.params.code ?? ""} view={page.params.view ?? ""}>
	<GuideScope code={page.params.code ?? ""} view={page.params.view ?? ""}>
		{@render children()}
	</GuideScope>
</ViewGate>
