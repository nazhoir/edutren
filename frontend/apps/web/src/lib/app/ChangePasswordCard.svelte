<script lang="ts">
import { EdutrenApiError } from "@edutren/api-client";
import { session } from "#lib";
import { goto } from "$app/navigation";
import Banner from "../shared/ui/Banner.svelte";
import Button from "../shared/ui/Button.svelte";
import { controlClass } from "../shared/ui/form/control";

// F1.07: ganti sandi akun sendiri. Server menegakkan panjang minimum,
// daftar sandi umum, dan larangan sandi sama dengan email/NIK, lalu
// mencabut semua sesi sehingga perangkat lain wajib masuk ulang.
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
		// Token akses dan refresh sesi ini juga dicabut server: masuk ulang.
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
