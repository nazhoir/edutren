<script lang="ts">
// PPDB applicant home (`homeFor` the PPDB_APPLICANT role). There is no file status
// endpoint for applicants yet, so this page shows the account and the
// stage of waiting for committee verification.

import { session } from "#lib";
import { goto } from "$app/navigation";
import Icon from "../../../../lib/shared/ui/Icon.svelte";

const applicant = $derived(
	session.activeContext?.role_code === "PPDB_APPLICANT",
);

async function logout() {
	await session.logout();
	await goto("/", { replaceState: true });
}
</script>

<svelte:head>
	<title>Status pendaftaran</title>
</svelte:head>

<section class="mx-auto max-w-2xl px-4 py-10">
	{#if !session.hydrated}
		<p class="text-sm text-slate-600" role="status">Memeriksa sesi…</p>
	{:else}
		<h1 class="text-2xl font-semibold tracking-tight text-slate-900">Status pendaftaran</h1>
		<div class="mt-6 rounded-xl border border-slate-200 bg-white p-5">
			<dl class="grid gap-4 text-sm sm:grid-cols-2">
				<div>
					<dt class="text-slate-500">Nama</dt>
					<dd class="mt-0.5 font-medium text-slate-900">{session.userName ?? "—"}</dd>
				</div>
				<div>
					<dt class="text-slate-500">Email</dt>
					<dd class="mt-0.5 text-slate-900">{session.userEmail ?? "—"}</dd>
				</div>
				<div class="sm:col-span-2">
					<dt class="text-slate-500">Lembaga tujuan</dt>
					<dd class="mt-0.5 text-slate-900">{session.activeContext?.workspace_name ?? "—"}</dd>
				</div>
			</dl>
		</div>
		{#if applicant}
			<div class="mt-4 flex gap-3 rounded-xl border border-amber-200 bg-amber-50 p-5 text-amber-900" role="status">
				<Icon name="clock" size={22} class="shrink-0" />
				<div>
					<h2 class="font-semibold">Menunggu verifikasi panitia</h2>
					<p class="mt-1 text-sm">
						Akun pendaftar sudah aktif. Panitia akan memeriksa data Anda dan menghubungi lewat email. Setelah diterima, panitia mengubah akses akun ini dan halaman ini ikut berganti.
					</p>
				</div>
			</div>
		{:else}
			<div class="mt-4 flex gap-3 rounded-xl border border-emerald-200 bg-emerald-50 p-5 text-emerald-900" role="status">
				<Icon name="check-circle" size={22} class="shrink-0" />
				<div>
					<h2 class="font-semibold">Pendaftaran sudah diproses</h2>
					<p class="mt-1 text-sm">Akun ini tidak lagi berstatus pendaftar.</p>
					<a href="/" class="mt-2 inline-block text-sm font-medium underline">Buka beranda akun</a>
				</div>
			</div>
		{/if}
		<button
			type="button"
			class="mt-6 inline-flex items-center gap-1.5 rounded-md border border-slate-300 bg-white px-4 py-2 text-sm font-medium text-slate-800 hover:bg-slate-50"
			onclick={logout}
		>
			<Icon name="logout" size={16} /> Keluar
		</button>
	{/if}
</section>
