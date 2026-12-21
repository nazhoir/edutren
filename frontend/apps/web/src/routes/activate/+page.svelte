<script lang="ts">
import {
	controlClass,
	controlMonoClass,
} from "../../lib/shared/ui/form/control";
import Logo from "../../lib/shared/ui/Logo.svelte";
import ThemeToggle from "../../lib/shared/ui/ThemeToggle.svelte";
// Activation of an invited account.

import { EdutrenApiError } from "@edutren/api-client";
import { activationSchema } from "@edutren/schemas";
import { onDestroy } from "svelte";
import { session } from "#lib";
import { goto } from "$app/navigation";
import { page } from "$app/state";
import { landingAfterAuth } from "../../lib/app/routes";
import Banner from "../../lib/shared/ui/Banner.svelte";
import Button from "../../lib/shared/ui/Button.svelte";
import Icon from "../../lib/shared/ui/Icon.svelte";
import Progress from "../../lib/shared/ui/Progress.svelte";

let token = $state(page.url.searchParams.get("token") ?? "");
let password = $state("");
let confirm = $state("");
let show = $state(false);
let errorMessage = $state<string | null>(null);
let submitting = $state(false);

const score = $derived(
	[
		password.length >= 8,
		/[a-z]/.test(password) && /[A-Z]/.test(password),
		/\d/.test(password),
		/[^A-Za-z0-9]/.test(password),
	].filter(Boolean).length,
);

async function handleSubmit(event: SubmitEvent) {
	event.preventDefault();
	errorMessage = null;

	const parsed = activationSchema.safeParse({ password, confirm });
	if (!parsed.success) {
		errorMessage =
			parsed.error.issues[0]?.message ?? "Periksa kembali kata sandi.";
		return;
	}
	if (!token.trim()) {
		errorMessage = "Tempel token aktivasi dari tautan undangan admin.";
		return;
	}

	submitting = true;
	// This page decides where to go after activation, not the client guard.
	session.authFlow = true;
	try {
		await session.client.activate({
			token: token.trim(),
			password: parsed.data.password,
		});
		await session.hydrate();
		await goto(
			landingAfterAuth({
				active: session.activeContext,
				availableCount: session.availableContexts.length,
			}),
			{ replaceState: true },
		);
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
	<title>Aktivasi akun · Edutren</title>
</svelte:head>

<div class="grid min-h-svh place-items-center px-4 py-10">
	<div class="w-full max-w-sm">
		<div class="flex items-center justify-between gap-2"><a href="/" class="inline-flex shrink-0 items-center" aria-label="Edutren, beranda"><Logo class="h-9 w-auto" /></a><ThemeToggle /></div>
		<section class="mt-6 space-y-4 rounded-xl border border-slate-200 bg-white p-6">
			<div>
				<h1 class="text-lg font-semibold text-slate-900">Aktivasi akun</h1>
				<p class="mt-1 text-sm text-slate-600">
					Akun dibuat oleh admin lembaga. Masukkan token undangan dan atur kata sandi baru Anda.
				</p>
			</div>

			{#if session.authenticated && !submitting}
				<Banner tone="info" title="Sesi lain sedang aktif">
					Anda masuk sebagai {session.userName ?? "pengguna lain"}. Mengaktifkan akun undangan ini akan
					mengganti sesi tersebut.
				</Banner>
			{/if}

			{#if errorMessage}
				<Banner tone="danger" title="Aktivasi gagal">{errorMessage}</Banner>
			{/if}

			<form onsubmit={handleSubmit} class="space-y-3" novalidate>
				<label class="block text-sm">
					<span class="mb-1 block font-medium text-slate-800">Token aktivasi</span>
					<input
						id="activate-token"
						type="text"
						bind:value={token}
						required
						placeholder="Tempel token dari tautan undangan"
						class={controlMonoClass}
					/>
				</label>

				<label class="block text-sm">
					<span class="mb-1 block font-medium text-slate-800">Kata sandi baru</span>
					<span class="flex">
						<input
							id="activate-password"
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

				<label class="block text-sm">
					<span class="mb-1 block font-medium text-slate-800">Ulangi kata sandi</span>
					<input
						id="activate-confirm"
						type={show ? "text" : "password"}
						autocomplete="new-password"
						bind:value={confirm}
						required
					 class={controlClass}
					/>
				</label>

				<Button type="submit" variant="primary" full loading={submitting}>Aktifkan akun</Button>
			</form>

			<p class="border-t border-slate-100 pt-3 text-center text-xs text-slate-600">
				Akun sudah aktif? <a href="/login" class="font-semibold text-teal-800 hover:underline">Masuk</a>
			</p>
		</section>
	</div>
</div>
