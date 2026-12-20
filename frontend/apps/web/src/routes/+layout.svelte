<script lang="ts">
import { goto } from "$app/navigation";
import { page } from "$app/state";
import "../app.css";
import { session } from "#lib";
import LiveShell from "../lib/app/LiveShell.svelte";
import { MODULE_NOT_ENABLED_EVENT } from "../lib/app/moduleSignals";
import {
	bypassGuestRedirect,
	homeFor,
	landingAfterAuth,
	loginHref,
	nextAllowedFor,
	routeAccess,
} from "../lib/app/routes";
import { hasOwnShell, shellAllowsView, usesAdminShell } from "../lib/app/shell";

const { children, data } = $props();

const path = $derived(page.url.pathname);
// Sebelum hidrasi: cookie sesi ada/tidak (dari server) agar tamu tidak melihat
// kerangka halaman terproteksi saat navigasi klien.
const allowed = $derived(
	shellAllowsView(path, session.hasSession(data?.sessionHint ?? true)),
);
// Sidebar admin dipakai bila ruang kerja sudah dipilih; tahap setup tampil penuh.
// Lihat `shell.ts` untuk alasannya (menu katalog tetap perlu terjangkau).
const useAdminShell = $derived(
	usesAdminShell({
		path,
		authenticated: session.authenticated,
		hasActiveContext: Boolean(session.activeContext),
		enabledModules: session.enabledModules,
	}),
);
// Halaman terautentikasi tanpa sidebar (mis. wizard `/onboarding` selama modul
// kosong) tetap butuh bantalan konten seperti `<main>` LiveShell; tanpa ini
// isinya menempel ke tepi jendela.
const bareWithPadding = $derived(session.authenticated && !hasOwnShell(path));
let hydrating = false;

// Modul dapat diaktifkan/dinonaktifkan admin lain kapan saja. Segarkan sesi
// saat tab kembali aktif (paling sering 1 menit sekali) dan segera bila server
// menolak dengan `MODULE_NOT_ENABLED` (jeda 5 detik mencegah badai permintaan),
// supaya menu dan gerbang modul mengikuti keadaan server.
$effect(() => {
	const onVisible = () => {
		if (document.visibilityState === "visible") void session.refresh(60_000);
	};
	const onModuleRejected = () => void session.refresh(5_000);
	document.addEventListener("visibilitychange", onVisible);
	window.addEventListener("focus", onVisible);
	window.addEventListener(MODULE_NOT_ENABLED_EVENT, onModuleRejected);
	return () => {
		document.removeEventListener("visibilitychange", onVisible);
		window.removeEventListener("focus", onVisible);
		window.removeEventListener(MODULE_NOT_ENABLED_EVENT, onModuleRejected);
	};
});

$effect(() => {
	const current = page.url.pathname;
	if (!session.hydrated && !hydrating) {
		hydrating = true;
		void session.hydrate();
	}
	if (!session.hydrated) return;
	const access = routeAccess(current);
	const active = session.activeContext;
	if (access === "protected" && !session.authenticated) {
		// Sertakan query agar alur SSO tidak kehilangan parameternya.
		void goto(loginHref(current, page.url.search), { replaceState: true });
		return;
	}
	if (!session.authenticated || session.authFlow) return;
	let target: string | null = null;
	if (access === "guest" && !bypassGuestRedirect(page.url)) {
		// Halaman tamu (masuk/aktivasi/setup) tidak relevan bagi yang sudah masuk.
		target = landingAfterAuth({
			next: page.url.searchParams.get("next"),
			active,
			availableCount: session.availableContexts.length,
		});
	} else if (
		current === "/" ||
		(access === "protected" && !nextAllowedFor(current, active))
	) {
		// Portal (siswa/wali/guru/pendaftar) punya beranda sendiri dan tidak
		// memakai halaman admin; rute staf juga ditolak server untuk konteks ini.
		target = homeFor(active);
	}
	if (target && target !== current && target !== current + page.url.search) {
		void goto(target, { replaceState: true });
	}
});
</script>

{#if useAdminShell}
	<LiveShell>
		{#if allowed}
			{@render children()}
		{:else}
			<p class="py-16 text-center text-sm text-slate-500">Memeriksa sesi…</p>
		{/if}
	</LiveShell>
{:else if !allowed}
	<div class="grid min-h-svh place-items-center bg-slate-50 text-sm text-slate-500">
		Memeriksa sesi…
	</div>
{:else if bareWithPadding}
	<div class="mx-auto w-full max-w-7xl px-4 py-5 pb-20 sm:px-6">
		{@render children()}
	</div>
{:else}
	{@render children()}
{/if}
