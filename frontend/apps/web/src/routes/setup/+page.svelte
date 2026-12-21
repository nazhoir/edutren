<script lang="ts">
import {
	controlClass,
	controlMonoClass,
} from "../../lib/shared/ui/form/control";
import Logo from "../../lib/shared/ui/Logo.svelte";
import ThemeToggle from "../../lib/shared/ui/ThemeToggle.svelte";
// Setup awal instans.

import { EdutrenApiError } from "@edutren/api-client";
import { setupSchema } from "@edutren/schemas";
import { onDestroy, onMount } from "svelte";
import { session } from "#lib";
import { goto } from "$app/navigation";
import SetupSteps from "../../lib/app/SetupSteps.svelte";
import Banner from "../../lib/shared/ui/Banner.svelte";
import Button from "../../lib/shared/ui/Button.svelte";
import Icon from "../../lib/shared/ui/Icon.svelte";
import Progress from "../../lib/shared/ui/Progress.svelte";

let fullName = $state("");
let nik = $state("");
let email = $state("");
let password = $state("");
let show = $state(false);
let errorMessage = $state<string | null>(null);
let checking = $state(true);
let submitting = $state(false);
/** Status instalasi tidak terbaca: server mati/jaringan putus. */
let statusError = $state<string | null>(null);

const score = $derived(
	[
		password.length >= 8,
		/[a-z]/.test(password) && /[A-Z]/.test(password),
		/\d/.test(password),
		/[^A-Za-z0-9]/.test(password),
	].filter(Boolean).length,
);

/**
 * Server tak terjangkau bukan alasan menampilkan formulir: isian apa pun akan
 * ditolak juga. Tampilkan jalan keluar (coba lagi) dan sembunyikan formulir
 * sampai status instalasi terbaca.
 */
async function checkStatus() {
	checking = true;
	statusError = null;
	try {
		const status = await session.client.setupStatus();
		if (!status.needs_setup) {
			await goto("/login");
			return;
		}
	} catch {
		statusError =
			"Tidak dapat menghubungi server. Pastikan layanan Edutren berjalan, lalu coba lagi.";
	} finally {
		checking = false;
	}
}

onMount(checkStatus);

async function handleSubmit(event: SubmitEvent) {
	event.preventDefault();
	errorMessage = null;

	const parsed = setupSchema.safeParse({
		full_name: fullName.trim(),
		nik: nik.trim(),
		email: email.trim(),
		password,
	});
	if (!parsed.success) {
		errorMessage =
			parsed.error.issues[0]?.message ?? "Periksa kembali isian formulir.";
		return;
	}

	submitting = true;
	// Halaman ini yang menentukan langkah berikutnya, bukan guard klien.
	session.authFlow = true;
	try {
		await session.client.setup(parsed.data);
		await session.hydrate();
		await goto("/setup/workspace", { replaceState: true });
	} catch (err) {
		errorMessage =
			err instanceof EdutrenApiError
				? err.message
				: "Gagal terhubung ke server.";
	} finally {
		submitting = false;
		session.authFlow = false;
	}
}

onDestroy(() => {
	session.authFlow = false;
});
</script>

<svelte:head>
	<title>Penyiapan awal · Edutren</title>
</svelte:head>

<div class="mx-auto max-w-2xl px-4 py-10">
	<div class="flex items-center justify-between gap-2"><a href="/" class="inline-flex shrink-0 items-center" aria-label="Edutren, beranda"><Logo class="h-9 w-auto" /></a><ThemeToggle /></div>
	<div class="mt-6">
		<SetupSteps current={1} />
	</div>

	<section class="mt-5 rounded-xl border border-slate-200 bg-white p-6">
		<h1 class="text-lg font-semibold text-slate-900">Buat admin instans pertama</h1>
		<p class="mt-1 text-sm text-slate-600">
			Hanya dilakukan sekali pada instalasi baru. Setelah akun dibuat, Anda akan diarahkan memilih bentuk ruang kerja (Yayasan atau lembaga mandiri).
		</p>

		{#if checking}
			<p class="mt-6 text-sm text-slate-500">Memeriksa status instalasi…</p>
		{:else if statusError}
			<div class="mt-5 space-y-4">
				<Banner tone="danger" title="Server tidak terjangkau">{statusError}</Banner>
				<Button variant="primary" icon="refresh" onclick={() => void checkStatus()}>
					Coba lagi
				</Button>
			</div>
		{:else}
			{#if errorMessage}
				<div class="mt-4">
					<Banner tone="danger" title="Penyiapan gagal">{errorMessage}</Banner>
				</div>
			{/if}

			<form onsubmit={handleSubmit} class="mt-5 space-y-4" novalidate>
				<label class="block text-sm">
					<span class="mb-1 block font-medium text-slate-800">Nama lengkap</span>
					<input
						id="setup-name"
						type="text"
						bind:value={fullName}
						required
					 class={controlClass}
					/>
				</label>

				<label class="block text-sm">
					<span class="mb-1 block font-medium text-slate-800">NIK (16 digit)</span>
					<input
						id="setup-nik"
						type="text"
						inputmode="numeric"
						maxlength="16"
						placeholder="16 digit angka sesuai KTP"
						bind:value={nik}
						required
						class={controlMonoClass}
					/>
					<span class="mt-1 block text-xs text-slate-500">NIK menjadi kunci penghubung identitas orang lintas modul dan lembaga.</span>
				</label>

				<label class="block text-sm">
					<span class="mb-1 block font-medium text-slate-800">E-mail admin</span>
					<input
						id="setup-email"
						type="email"
						bind:value={email}
						required
						placeholder="admin@yayasan.or.id"
					 class={controlClass}
					/>
				</label>

				<label class="block text-sm">
					<span class="mb-1 block font-medium text-slate-800">Kata sandi (minimal 8 karakter)</span>
					<span class="flex">
						<input
							id="setup-password"
							type={show ? "text" : "password"}
							autocomplete="new-password"
							bind:value={password}
							required
							class="min-h-11 w-full rounded-l-md border border-slate-300 px-3 text-sm text-slate-900 focus:border-teal-700"
						/>
						<button
							type="button"
							class="grid w-11 shrink-0 place-items-center rounded-r-md border border-l-0 border-slate-300 text-slate-600 hover:bg-slate-50"
							aria-label={show ? "Sembunyikan kata sandi" : "Tampilkan kata sandi"}
							onclick={() => (show = !show)}
						>
							<Icon name={show ? "eye-off" : "eye"} size={17} />
						</button>
					</span>
				</label>

				<Progress
					value={score}
					max={4}
					tone={score >= 3 ? "success" : score >= 2 ? "warning" : "danger"}
					label="Kekuatan: {['sangat lemah', 'lemah', 'cukup', 'kuat', 'sangat kuat'][score]}"
				/>

				<div class="pt-2">
					<Button type="submit" variant="primary" full iconRight="arrow-right" loading={submitting}>
						Buat admin &amp; lanjutkan
					</Button>
				</div>
			</form>
		{/if}
	</section>
</div>
