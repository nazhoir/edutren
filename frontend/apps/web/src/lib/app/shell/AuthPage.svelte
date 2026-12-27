<script lang="ts">
// Frame of the pages a guest sees next to the sign-in page: activation, forgotten and new password.
import type { Snippet } from "svelte";
import Logo from "../../shared/ui/Logo.svelte";
import PoweredByEdutren from "../../shared/ui/PoweredByEdutren.svelte";
import ThemeToggle from "../../shared/ui/ThemeToggle.svelte";

interface Props {
	title: string;
	intro?: string;
	children: Snippet;
}

const { title, intro, children }: Props = $props();
</script>

<svelte:head>
	<title>{title} · Edutren</title>
	<!-- These addresses can hold a one-time token; other sites must not receive it. -->
	<meta name="referrer" content="no-referrer" />
</svelte:head>

<main class="grid min-h-svh place-items-center px-4 py-10">
	<div class="w-full max-w-sm">
		<div class="flex items-center justify-between gap-2">
			<a href="/" class="inline-flex shrink-0 items-center" aria-label="Edutren, beranda"><Logo class="h-9 w-auto" /></a>
			<ThemeToggle />
		</div>
		<section class="mt-6 space-y-4 rounded-xl border border-slate-200 bg-white p-6">
			<div>
				<h1 class="text-lg font-semibold text-slate-900">{title}</h1>
				{#if intro}<p class="mt-1 text-sm text-slate-600">{intro}</p>{/if}
			</div>
			{@render children()}
		</section>
		<footer class="mt-4"><PoweredByEdutren class="justify-center" /></footer>
	</div>
</main>
