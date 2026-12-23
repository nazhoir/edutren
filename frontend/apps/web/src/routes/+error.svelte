<script lang="ts">
// Shared error page: replaces SvelteKit's default screen that only
// shows "Internal Error" without a way out. The server message is used
// when it is informative; default messages (`Not Found`) are replaced with a sentence
// users understand. There is always a way back home; the module catalogue is for managers.
import { page } from "$app/state";
import { managesWorkspace } from "../lib/app/sessionNav";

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

<div class="mx-auto flex min-h-[60vh] max-w-xl flex-col items-center justify-center gap-3 px-4 py-16 text-center">
	<p class="text-xs font-semibold tracking-wide text-teal-800 uppercase">Galat {status}</p>
	<h1 class="text-2xl font-semibold tracking-tight text-slate-900">
		{notFound ? "Halaman tidak ditemukan" : "Halaman tidak dapat ditampilkan"}
	</h1>
	<p class="max-w-md text-sm text-slate-600">{message}</p>
	<div class="mt-2 flex flex-wrap justify-center gap-2">
		<a
			href="/"
			class="inline-flex min-h-10 items-center rounded-md bg-teal-700 px-4 text-sm font-semibold text-white hover:bg-teal-800"
		>
			Kembali ke beranda
		</a>
		{#if managesWorkspace()}
			<a
				href="/apps"
				class="inline-flex min-h-10 items-center rounded-md border border-slate-300 bg-white px-4 text-sm font-medium text-slate-800 hover:bg-slate-50"
			>
				Katalog modul
			</a>
		{/if}
	</div>
</div>
