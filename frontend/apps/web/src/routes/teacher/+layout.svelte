<script lang="ts">
// The teaching room uses the same sidebar frame (LiveShell + role menu).
import type { Snippet } from "svelte";
import LiveShell from "../../lib/app/shell/LiveShell.svelte";
import { sessionNavInput } from "../../lib/app/shell/sessionNav";
import {
	TEACHING_FRAME,
	buildTeachingNav,
} from "../../lib/app/shell/teachingRoom";

const { children }: { children: Snippet } = $props();
</script>

<LiveShell {...TEACHING_FRAME} customNav={buildTeachingNav(sessionNavInput())}>
	{@render children()}
</LiveShell>
