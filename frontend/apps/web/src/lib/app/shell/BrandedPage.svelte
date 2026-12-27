<script lang="ts">
// A page outside every frame (session check, errors, handing over to the app): the logo on top,
// one message below it.
import type { Snippet } from "svelte";
import Logo from "../../shared/ui/Logo.svelte";

const { children }: { children: Snippet } = $props();
</script>

<main class="flex min-h-svh flex-col items-center justify-center gap-6 bg-slate-50 px-4 py-10 text-center text-slate-900">
	<Logo class="h-9 w-auto" />
	{@render children()}
</main>
