<script lang="ts">
	import { goto } from "$app/navigation";
	import { page } from "$app/state";
	import { PostrenApiError } from "@postren/api-client";
	import { activationSchema } from "@postren/schemas";
	import { ErrorState } from "@postren/ui";
	import { session } from "#lib";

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
			errorMessage = parsed.error.issues[0]?.message ?? "Input tidak valid.";
			return;
		}
		if (!token.trim()) {
			errorMessage = "Tempel tautan/token aktivasi dari admin.";
			return;
		}

		submitting = true;
		try {
			const res = await session.client.activate({
				token: token.trim(),
				password: parsed.data.password,
			});
			session.setTokens(res.access_token, res.refresh_token);
			await session.hydrate();
			await goto("/apps");
		} catch (err) {
			errorMessage =
				err instanceof PostrenApiError ? err.message : "Gagal terhubung ke server.";
		} finally {
			submitting = false;
		}
	}
</script>

<svelte:head>
	<title>Aktivasi Akun | Postren</title>
</svelte:head>

<div class="mx-auto max-w-md rounded-xl border border-slate-200 bg-white p-6 md:p-8">
	<h1 class="text-xl font-bold text-slate-900">Aktivasi Akun</h1>
	<p class="mt-1 text-sm text-slate-600">
		Pendaftaran mandiri ditutup. Akun dibuat oleh admin lembaga; aktifkan dengan tautan undangan.
	</p>

	{#if errorMessage}
		<div class="mt-4">
			<ErrorState title="Aktivasi Gagal" message={errorMessage} />
		</div>
	{/if}

	<form onsubmit={handleSubmit} class="mt-5 space-y-4">
		<div>
			<label for="activate-token" class="block text-sm font-medium text-slate-800">Token Aktivasi</label>
			<input
				id="activate-token"
				type="text"
				bind:value={token}
				required
				class="mt-1 block min-h-11 w-full rounded-md border border-slate-300 px-3 py-2 font-mono text-xs text-slate-900 focus:border-teal-700"
			/>
		</div>

		<div>
			<label for="activate-password" class="block text-sm font-medium text-slate-800">
				Kata Sandi Baru (Min. 8 Karakter)
			</label>
			<input
				id="activate-password"
				type="password"
				bind:value={password}
				required
				class="mt-1 block min-h-11 w-full rounded-md border border-slate-300 px-3 py-2 text-sm text-slate-900 focus:border-teal-700"
			/>
		</div>

		<div>
			<label for="activate-confirm" class="block text-sm font-medium text-slate-800">Ulangi Kata Sandi</label>
			<input
				id="activate-confirm"
				type="password"
				bind:value={confirm}
				required
				class="mt-1 block min-h-11 w-full rounded-md border border-slate-300 px-3 py-2 text-sm text-slate-900 focus:border-teal-700"
			/>
		</div>

		<button
			type="submit"
			disabled={submitting}
			class="min-h-11 w-full cursor-pointer rounded-md bg-teal-700 px-4 py-2 text-sm font-semibold text-white hover:bg-teal-800 disabled:cursor-not-allowed disabled:opacity-60"
		>
			{submitting ? "Mengaktifkan…" : "Aktifkan Akun"}
		</button>
	</form>

	<p class="mt-4 text-center text-sm text-slate-600">
		Sudah aktif? <a href="/login" class="font-semibold text-teal-700 hover:underline">Masuk</a>
	</p>
</div>
