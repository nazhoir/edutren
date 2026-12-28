<script lang="ts">
import { EdutrenApiError } from "@edutren/api-client";
import { session } from "#lib";
import { goto } from "$app/navigation";
import Banner from "../../shared/ui/Banner.svelte";
import Button from "../../shared/ui/Button.svelte";
import { controlClass } from "../../shared/ui/form/control";

// F1.07: change your own account password. The server enforces the minimum length,
// the common password list, and the ban on a password equal to the email/NIK, then
// revokes all sessions so other devices must sign in again.
let currentPassword = $state("");
let newPassword = $state("");
let confirmPassword = $state("");
let busy = $state(false);
let error = $state<string | null>(null);
let done = $state(false);

const mismatch = $derived(
	confirmPassword.length > 0 && newPassword !== confirmPassword,
);

async function submit(event: SubmitEvent) {
	event.preventDefault();
	error = null;
	done = false;
	if (newPassword !== confirmPassword) {
		error = "Konfirmasi sandi baru tidak sama.";
		return;
	}
	busy = true;
	try {
		await session.client.changePassword({
			current_password: currentPassword,
			new_password: newPassword,
		});
		currentPassword = "";
		newPassword = "";
		confirmPassword = "";
		done = true;
		// This session's access and refresh tokens are also revoked by the server: sign in again.
		await session.logout();
		await goto("/login");
	} catch (err) {
		error =
			err instanceof EdutrenApiError ? err.message : "Gagal mengganti sandi.";
	} finally {
		busy = false;
	}
}
</script>

<form onsubmit={submit} class="space-y-3" autocomplete="off">
	<h2 class="text-sm font-semibold text-slate-900">Ganti sandi</h2>
	<label class="block text-sm">
		<span class="mb-1 block font-medium text-slate-800">Sandi saat ini</span>
		<input type="password" bind:value={currentPassword} required autocomplete="current-password" class={controlClass} />
	</label>
	<a href="/forgot-password" class="inline-flex min-h-11 items-center text-xs font-semibold text-teal-800 hover:underline">Lupa sandi saat ini?</a>
	<label class="block text-sm">
		<span class="mb-1 block font-medium text-slate-800">Sandi baru</span>
		<input type="password" bind:value={newPassword} required autocomplete="new-password" class={controlClass} />
	</label>
	<label class="block text-sm">
		<span class="mb-1 block font-medium text-slate-800">Ulangi sandi baru</span>
		<input type="password" bind:value={confirmPassword} required autocomplete="new-password" aria-invalid={mismatch} class={controlClass} />
	</label>
	{#if mismatch}
		<p class="text-xs text-rose-700">Konfirmasi belum sama dengan sandi baru.</p>
	{/if}
	<p class="text-xs text-slate-500">Setelah sandi diganti, semua perangkat, termasuk yang ini, keluar otomatis dan perlu masuk ulang.</p>
	<Button type="submit" variant="primary" loading={busy} disabled={mismatch}>Simpan sandi</Button>
	{#if error}
		<Banner tone="danger">{error}</Banner>
	{/if}
	{#if done}
		<Banner tone="success">Sandi berhasil diganti. Mengalihkan ke halaman masuk…</Banner>
	{/if}
</form>
