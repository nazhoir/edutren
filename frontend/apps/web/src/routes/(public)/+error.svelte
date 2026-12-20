<script lang="ts">
// Galat halaman publik tetap di dalam kerangka situs; pengunjung tamu tidak
// diberi tautan ke panel admin.
import { page } from "$app/state";

const status = $derived(page.status ?? 500);
const notFound = $derived(status === 404);
const raw = $derived(page.error?.message?.trim() ?? "");
const message = $derived(
	raw && !/^(not found|internal error)$/i.test(raw)
		? raw
		: notFound
			? "Halaman yang Anda cari tidak ada di situs ini."
			: "Halaman belum dapat ditampilkan. Coba muat ulang beberapa saat lagi.",
);
</script>

<svelte:head>
	<title>{notFound ? "Halaman tidak ditemukan" : `Galat ${status}`}</title>
</svelte:head>

<div class="mx-auto flex min-h-[50vh] max-w-xl flex-col items-center justify-center gap-3 px-4 py-16 text-center">
	<p class="text-xs font-semibold tracking-wide text-teal-800 uppercase">Galat {status}</p>
	<h1 class="text-2xl font-semibold tracking-tight text-slate-900">
		{notFound ? "Halaman tidak ditemukan" : "Halaman tidak dapat ditampilkan"}
	</h1>
	<p class="max-w-md text-sm text-slate-600">{message}</p>
	<a
		href="/"
		class="mt-2 inline-flex min-h-10 items-center rounded-md bg-teal-700 px-4 text-sm font-semibold text-white hover:bg-teal-800"
	>
		Kembali ke beranda
	</a>
</div>
