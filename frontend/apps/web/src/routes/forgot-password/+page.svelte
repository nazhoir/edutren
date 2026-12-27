<script lang="ts">
// Forgotten password: ask for a link. The answer never says whether the account exists.
import { EdutrenApiError } from "@edutren/api-client";
import { onMount } from "svelte";
import { session } from "#lib";
import { page } from "$app/state";
import AuthPage from "../../lib/app/shell/AuthPage.svelte";
import Banner from "../../lib/shared/ui/Banner.svelte";
import Button from "../../lib/shared/ui/Button.svelte";
import { controlClass } from "../../lib/shared/ui/form/control";

let identifier = $state("");
let sending = $state(false);
let answer = $state<string | null>(null);
let error = $state<string | null>(null);
let providers = $state<{ label: string; password_url: string }[]>([]);

onMount(async () => {
	// Accounts of these providers have no password here, so point to theirs.
	providers = await session.client
		.publicSsoUpstreams(page.url.hostname)
		.catch(() => []);
});

async function send(event?: SubmitEvent) {
	event?.preventDefault();
	error = null;
	if (!identifier.trim()) {
		error = "Isi e-mail atau nomor HP akun Anda.";
		return;
	}
	sending = true;
	try {
		const result = await session.client.forgotPassword({
			identifier: identifier.trim(),
			host: page.url.hostname,
		});
		answer = result.message;
	} catch (err) {
		error =
			err instanceof EdutrenApiError
				? err.message
				: "Tidak dapat terhubung ke server Edutren.";
	} finally {
		sending = false;
	}
}
</script>

<AuthPage title="Lupa kata sandi" intro="Kami kirim link ke e-mail akun Anda untuk membuat kata sandi baru.">
	{#if answer}
		<div role="status"><Banner tone="info" title="Periksa e-mail Anda">{answer}</Banner></div>
		<p class="text-sm text-slate-600">Link berlaku 2 jam. Periksa juga folder spam.</p>
		{#if error}<div role="alert"><Banner tone="danger">{error}</Banner></div>{/if}
		<Button full loading={sending} onclick={() => void send()}>Kirim lagi</Button>
	{:else}
		<form onsubmit={send} class="space-y-4" novalidate>
			<label class="block text-sm">
				<span class="mb-1 block font-medium text-slate-800">E-mail atau Nomor HP</span>
				<input id="forgot-identifier" type="text" autocomplete="username" bind:value={identifier} placeholder="nama@lembaga.sch.id" required class={controlClass} />
			</label>
			{#if error}<div role="alert"><Banner tone="danger">{error}</Banner></div>{/if}
			<Button type="submit" variant="primary" full loading={sending}>Kirim link</Button>
		</form>
	{/if}

	{#if providers.length > 0}
		<div class="border-t border-slate-100 pt-3 text-sm text-slate-600">
			<p>Biasanya masuk lewat akun lain? Atur kata sandinya di sana:</p>
			<ul class="mt-1">
				{#each providers as provider (provider.label)}
					<li>
						<a href={provider.password_url} class="inline-flex min-h-11 items-center font-semibold text-teal-800 hover:underline">Lupa kata sandi {provider.label}</a>
					</li>
				{/each}
			</ul>
		</div>
	{/if}

	<div class="space-y-1 border-t border-slate-100 pt-3 text-center text-xs text-slate-600">
		<p>Tidak bisa membuka e-mail ini? Hubungi admin lembaga.</p>
		<a href="/login" class="inline-flex min-h-11 items-center font-semibold text-teal-800 hover:underline">Kembali ke halaman masuk</a>
	</div>
</AuthPage>
