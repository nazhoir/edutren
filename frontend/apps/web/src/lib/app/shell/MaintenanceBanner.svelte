<script lang="ts">
// The notice an instance admin writes in Settings, shown on every page before planned work.
import { onMount } from "svelte";
import { session } from "#lib";
import { Banner } from "../../shared/ui/index";

const EVERY_MS = 5 * 60_000;
let text = $state<string | null>(null);
let closed = $state<string | null>(null);

async function load() {
	try {
		text = (await session.client.systemStatus()).maintenance_banner;
	} catch {
		// The page itself reports a server that cannot be reached.
	}
}

onMount(() => {
	void load();
	const timer = setInterval(() => void load(), EVERY_MS);
	return () => clearInterval(timer);
});
</script>

{#if text && text !== closed}
	<div class="border-b border-amber-200 bg-amber-50 px-4 py-2 print:hidden">
		<div class="mx-auto max-w-7xl"><Banner tone="warning" onDismiss={() => (closed = text)}>{text}</Banner></div>
	</div>
{/if}
