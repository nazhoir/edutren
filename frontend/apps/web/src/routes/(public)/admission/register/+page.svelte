<script lang="ts">
// PPDB/PMB self-registration (Phase 4). The account is locked to the
// PPDB_APPLICANT role until the committee promotes it; the proxy stores the session
// in an HttpOnly cookie and the applicant is sent to the status page.

import { EdutrenApiError } from "@edutren/api-client";
import { onDestroy } from "svelte";
import { session } from "#lib";
import { goto } from "$app/navigation";

const { data } = $props();

let fullName = $state("");
let nik = $state("");
let email = $state("");
let password = $state("");
let errorMessage = $state<string | null>(null);
let submitting = $state(false);

const MESSAGES: Record<string, string> = {
	ACCOUNT_ALREADY_EXISTS:
		"Email atau NIK ini sudah terdaftar. Masuk dengan akun tersebut.",
	PPDB_NOT_OPEN: "Pendaftaran sedang ditutup oleh lembaga.",
	INVALID_NIK: "NIK harus 16 digit angka.",
};

function validate(): string | null {
	if (fullName.trim().length < 2) return "Nama lengkap minimal 2 karakter.";
	if (!/^\d{16}$/.test(nik.trim())) return "NIK harus 16 digit angka.";
	if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email.trim()))
		return "Alamat email tidak valid.";
	if (password.length < 8) return "Kata sandi minimal 8 karakter.";
	return null;
}

async function submit(event: SubmitEvent) {
	event.preventDefault();
	errorMessage = validate();
	if (errorMessage) return;
	submitting = true;
	session.authFlow = true;
	try {
		await session.client.ppdbRegister({
			full_name: fullName.trim(),
			nik: nik.trim(),
			email: email.trim(),
			password,
			institution_id: data.institutionId,
		});
		await session.hydrate();
		await goto("/admission/status", { replaceState: true });
	} catch (err) {
		errorMessage =
			err instanceof EdutrenApiError
				? (MESSAGES[err.body.code] ?? err.message)
				: "Gagal terhubung ke server.";
	} finally {
		submitting = false;
		session.authFlow = false;
	}
}

onDestroy(() => {
	session.authFlow = false;
});

const field =
	"mt-1 w-full rounded-md border border-slate-300 px-3 py-2 text-sm focus:border-teal-600 focus:outline-none";
</script>

<svelte:head>
	<title>Formulir pendaftaran · {data.site.workspace_name ?? "Edutren"}</title>
</svelte:head>

<section class="mx-auto max-w-md px-4 py-10">
	<a href="/admission" class="text-sm font-medium text-teal-800 hover:text-teal-900">&larr; Informasi pendaftaran</a>
	<h1 class="mt-3 text-2xl font-semibold tracking-tight text-slate-900">Buat akun pendaftar</h1>
	<p class="mt-1 text-sm text-slate-600">
		Untuk {data.site.workspace_name ?? "lembaga ini"}. Data dipakai panitia untuk menghubungi Anda.
	</p>
	<form class="mt-6 space-y-4 rounded-xl border border-slate-200 bg-white p-5" onsubmit={submit} novalidate>
		<label class="block text-sm font-medium text-slate-800">
			Nama lengkap calon peserta didik
			<input class={field} bind:value={fullName} autocomplete="name" required />
		</label>
		<label class="block text-sm font-medium text-slate-800">
			NIK
			<input class={field} bind:value={nik} inputmode="numeric" maxlength="16" autocomplete="off" required />
			<span class="mt-1 block text-xs font-normal text-slate-500">16 digit sesuai Kartu Keluarga.</span>
		</label>
		<label class="block text-sm font-medium text-slate-800">
			Email
			<input class={field} type="email" bind:value={email} autocomplete="email" required />
		</label>
		<label class="block text-sm font-medium text-slate-800">
			Kata sandi
			<input class={field} type="password" bind:value={password} autocomplete="new-password" minlength="8" required />
			<span class="mt-1 block text-xs font-normal text-slate-500">Minimal 8 karakter.</span>
		</label>
		{#if errorMessage}
			<p class="rounded-md bg-red-50 px-3 py-2 text-sm text-red-800" role="alert">{errorMessage}</p>
		{/if}
		<button
			type="submit"
			class="w-full rounded-md bg-teal-700 px-4 py-2.5 text-sm font-medium text-white hover:bg-teal-800 disabled:opacity-60"
			disabled={submitting}
		>
			{submitting ? "Mendaftarkan…" : "Daftar"}
		</button>
		<p class="text-center text-xs text-slate-500">
			Sudah punya akun? <a href="/login?next=%2Fadmission%2Fstatus" class="font-medium text-teal-800 hover:underline">Masuk</a>
		</p>
	</form>
</section>
