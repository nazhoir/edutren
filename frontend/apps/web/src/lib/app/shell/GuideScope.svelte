<script lang="ts">
// Hands the current screen's workflow guides to its `PageHeader`, whichever component draws it.
import { type Snippet, setContext } from "svelte";
import { session } from "#lib";
import { page } from "$app/state";
import { PAGE_GUIDE } from "../../shared/ui/pageGuide";
import { sessionNavInput } from "./sessionNav";
import { resolveViewKey } from "../viewSlugs";
import WorkflowGuide from "./WorkflowGuide.svelte";
import { guidesForView } from "./workflows";

const {
	code,
	view,
	children,
}: { code: string; view: string; children: Snippet } = $props();

const guides = $derived(
	page.route.id?.endsWith("/import")
		? []
		: guidesForView(code, resolveViewKey(code, view), {
				...sessionNavInput(),
				foundationId: session.activeContext?.foundation_id,
			}),
);

setContext(PAGE_GUIDE, panel);
</script>

{#snippet panel()}
	{#if guides.length}
		<div class="mt-4 space-y-2">
			{#each guides as guide (guide.key)}<WorkflowGuide {guide} />{/each}
		</div>
	{/if}
{/snippet}

{@render children()}
