<script lang="ts">
// Module submenu links in the sidebar (`/modules/<code>/<view>`) — picks the same view tab
// as the one used by the parent page `/modules/<code>`.
import { page } from "$app/state";
import DynamicModuleView from "../../../../lib/app/data/DynamicModuleView.svelte";
import { resolveViewKey } from "../../../../lib/app/viewSlugs";

const code = $derived(page.params.code ?? "");
const view = $derived(resolveViewKey(code, page.params.view ?? ""));
/** A menu may open the list with only the reader's own rows. */
const query = $derived(
	page.url.searchParams.get("mine") === "true" ? { mine: "true" } : undefined,
);
</script>

<DynamicModuleView {code} viewKey={view} {query} />
