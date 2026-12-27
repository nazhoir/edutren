<script lang="ts">
// Choose a new password with a one-time link.
import { EdutrenApiError } from "@edutren/api-client";
import { activationSchema } from "@edutren/schemas";
import { onMount } from "svelte";
import { session } from "#lib";
import { page } from "$app/state";
import AuthPage from "../../../lib/app/shell/AuthPage.svelte";
import NewPasswordFields from "../../../lib/app/settings/NewPasswordFields.svelte";
import Banner from "../../../lib/shared/ui/Banner.svelte";
import Button from "../../../lib/shared/ui/Button.svelte";

const token = page.params.token ?? "";

let step = $state<"checking" | "offline" | "invalid" | "ready" | "done">(
	"checking",
);
let password = $state("");
let confirm = $state("");
let saving = $state(false);
let error = $state<string | null>(null);

async function check() {
	step = "checking";
	try {
		const { valid } = await session.client.checkResetToken(token);
		step = valid ? "ready" : "invalid";
	} catch {
		step = "offline";
	}
}

onMount(() => void check());

async function submit(event: SubmitEvent) {
	event.preventDefault();
	error = null;
	const parsed = activationSchema.safeParse({ password, confirm });
	if (!parsed.success) {
		error = parsed.error.issues[0]?.message ?? "Periksa kembali kata sandi.";
		return;
	}
	saving = true;
	try {
		await session.client.resetPassword({
			token,
			password: parsed.data.password,
		});
		// The server ended every session; drop this browser's one too.
		await session.logout();
		step = "done";
	} catch (err) {
		if (err instanceof EdutrenApiError) {
			if (err.body.code === "RESET_LINK_INVALID") step = "invalid";
			error = err.message;
		} else {
			error = "Tidak dapat terhubung ke server Edutren.";
		}
	} finally {
		saving = false;
	}
}
</script>

<AuthPage
	title={step === "done" ? "Kata sandi sudah diganti" : "Buat kata sandi baru"}
	intro={step === "done"
		? "Semua perangkat dikeluarkan. Masuk lagi dengan kata sandi baru."
		: step === "ready"
			? "Setelah disimpan, semua perangkat yang masuk dengan akun ini dikeluarkan."
			: undefined}
>
	{#if step === "checking"}
		<p class="text-sm text-slate-600" role="status">Memeriksa link…</p>
	{:else if step === "offline"}
		<Banner tone="danger">Link belum bisa diperiksa. Periksa koneksi internet Anda.</Banner>
		<Button full onclick={() => void check()}>Periksa lagi</Button>
	{:else if step === "invalid"}
		<Banner tone="warning" title="Link tidak berlaku">Link ini sudah dipakai atau kedaluwarsa.</Banner>
		<Button variant="primary" full href="/forgot-password">Minta link baru</Button>
	{:else if step === "done"}
		<Button variant="primary" full href="/login">Masuk</Button>
	{:else}
		<form onsubmit={submit} class="space-y-3" novalidate>
			<NewPasswordFields prefix="reset" bind:password bind:confirm />
			{#if error}<div role="alert"><Banner tone="danger">{error}</Banner></div>{/if}
			<Button type="submit" variant="primary" full loading={saving}>Simpan kata sandi</Button>
		</form>
	{/if}
</AuthPage>
