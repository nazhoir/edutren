<script lang="ts">
// Shared error page: replaces SvelteKit's default screen that only
// shows "Internal Error" without a way out. The server message is used
// when it is informative; default messages (`Not Found`) are replaced with a sentence
// users understand. There is always a way back home; the module catalogue is for managers.
import { page } from "$app/state";
import { session } from "#lib";
import BrandedPage from "../lib/app/shell/BrandedPage.svelte";
import { managesWorkspace } from "../lib/app/shell/sessionNav";
import { usesAdminShell } from "../lib/app/shell/shell";
import { Button } from "../lib/shared/ui/index";

/** Inside the sidebar frame the logo is on screen already. */
const framed = $derived(
	usesAdminShell({
		path: page.url.pathname,
		authenticated: session.authenticated,
		hasActiveContext: Boolean(session.activeContext),
		enabledModules: session.enabledModules,
	}),
);
const status = $derived(page.status ?? 500);
const notFound = $derived(status === 404);
const raw = $derived(page.error?.message?.trim() ?? "");
const message = $derived(
	raw && !/^(not found|internal error)$/i.test(raw)
		? raw
		: notFound
			? "Halaman yang Anda cari tidak ada atau sudah dipindahkan."
			: "Terjadi kesalahan di aplikasi. Coba muat ulang halaman ini.",
);
</script>

<svelte:head>
	<title>{notFound ? "Halaman tidak ditemukan" : `Galat ${status}`} · Edutren</title>
</svelte:head>

{#snippet body()}
	<div class="flex max-w-xl flex-col items-center gap-3">
		<p class="text-xs font-semibold text-teal-800">Galat {status}</p>
		<h1 class="text-2xl font-semibold tracking-tight text-slate-900">
			{notFound ? "Halaman tidak ditemukan" : "Halaman tidak dapat ditampilkan"}
		</h1>
		<p class="max-w-md text-sm text-slate-600">{message}</p>
		<div class="mt-2 flex flex-wrap justify-center gap-2">
			<Button variant="primary" href="/">Kembali ke beranda</Button>
			{#if managesWorkspace()}<Button href="/apps">Katalog modul</Button>{/if}
		</div>
	</div>
{/snippet}

{#if framed}
	<div class="grid min-h-[60vh] place-items-center text-center">{@render body()}</div>
{:else}
	<BrandedPage>{@render body()}</BrandedPage>
{/if}
