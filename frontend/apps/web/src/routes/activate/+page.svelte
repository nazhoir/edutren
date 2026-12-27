<script lang="ts">
// Activation of an invited account.

import { EdutrenApiError } from "@edutren/api-client";
import { activationSchema } from "@edutren/schemas";
import { onDestroy } from "svelte";
import { session } from "#lib";
import { goto } from "$app/navigation";
import { page } from "$app/state";
import AuthPage from "../../lib/app/shell/AuthPage.svelte";
import NewPasswordFields from "../../lib/app/settings/NewPasswordFields.svelte";
import { landingAfterAuth } from "../../lib/app/shell/routes";
import Banner from "../../lib/shared/ui/Banner.svelte";
import Button from "../../lib/shared/ui/Button.svelte";
import { controlMonoClass } from "../../lib/shared/ui/form/control";

let token = $state(page.url.searchParams.get("token") ?? "");
let password = $state("");
let confirm = $state("");
let errorMessage = $state<string | null>(null);
let submitting = $state(false);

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

<AuthPage
	title="Aktivasi akun"
	intro="Akun dibuat oleh admin lembaga. Masukkan token undangan dan atur kata sandi baru Anda."
>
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

		<NewPasswordFields prefix="activate" bind:password bind:confirm />

		<Button type="submit" variant="primary" full loading={submitting}>Aktifkan akun</Button>
	</form>

	<p class="border-t border-slate-100 pt-3 text-center text-xs text-slate-600">
		Akun sudah aktif? <a href="/login" class="font-semibold text-teal-800 hover:underline">Masuk</a>
	</p>
</AuthPage>
