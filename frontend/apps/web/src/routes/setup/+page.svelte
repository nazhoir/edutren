<script lang="ts">
	import { onMount } from "svelte";
	import { goto } from "$app/navigation";
	import { PostrenApiError } from "@postren/api-client";
	import { setupSchema } from "@postren/schemas";
	import { ErrorState } from "@postren/ui";
	import { session } from "#lib";

	let fullName = $state("");
	let email = $state("");
	let password = $state("");
	let errorMessage = $state<string | null>(null);
	let checking = $state(true);
	let submitting = $state(false);

	onMount(async () => {
		try {
			const status = await session.client.setupStatus();
			if (!status.needs_setup) {
				await goto("/login");
				return;
			}
		} catch {
			errorMessage = "Tidak dapat menghubungi server. Coba muat ulang halaman.";
		} finally {
			checking = false;
		}
	});

	async function handleSubmit(event: SubmitEvent) {
		event.preventDefault();
		errorMessage = null;

		const parsed = setupSchema.safeParse({
			full_name: fullName,
			email,
			password,
		});
		if (!parsed.success) {
			errorMessage = parsed.error.issues[0]?.message ?? "Input tidak valid.";
			return;
		}

		submitting = true;
		try {
			const res = await session.client.setup(parsed.data);
			session.setTokens(res.access_token, res.refresh_token);
			await session.hydrate();
			await goto("/onboarding");
		} catch (err) {
			errorMessage =
				err instanceof PostrenApiError ? err.message : "Gagal terhubung ke server.";
		} finally {
			submitting = false;
		}
	}
</script>

<svelte:head>
	<title>Penyiapan Awal | Postren</title>
</svelte:head>

<div class="mx-auto max-w-md rounded-xl border border-slate-200 bg-white p-6 md:p-8">
	<h1 class="text-xl font-bold text-slate-900">Penyiapan Awal Instalasi</h1>
	<p class="mt-1 text-sm text-slate-600">
		Instalasi ini belum punya admin. Buat akun admin global pertama — hanya bisa dilakukan sekali.
	</p>

	{#if checking}
		<p class="mt-6 text-sm text-slate-500">Memeriksa status instalasi…</p>
	{:else}
		{#if errorMessage}
			<div class="mt-4">
				<ErrorState title="Penyiapan Gagal" message={errorMessage} />
			</div>
		{/if}

		<form onsubmit={handleSubmit} class="mt-5 space-y-4">
			<div>
				<label for="setup-name" class="block text-sm font-medium text-slate-800">Nama Lengkap</label>
				<input
					id="setup-name"
					type="text"
					bind:value={fullName}
					required
					class="mt-1 block min-h-11 w-full rounded-md border border-slate-300 px-3 py-2 text-sm text-slate-900 focus:border-teal-700"
				/>
			</div>

			<div>
				<label for="setup-email" class="block text-sm font-medium text-slate-800">Email Admin</label>
				<input
					id="setup-email"
					type="email"
					bind:value={email}
					required
					class="mt-1 block min-h-11 w-full rounded-md border border-slate-300 px-3 py-2 text-sm text-slate-900 focus:border-teal-700"
				/>
			</div>

			<div>
				<label for="setup-password" class="block text-sm font-medium text-slate-800">
					Kata Sandi (Min. 8 Karakter)
				</label>
				<input
					id="setup-password"
					type="password"
					bind:value={password}
					required
					class="mt-1 block min-h-11 w-full rounded-md border border-slate-300 px-3 py-2 text-sm text-slate-900 focus:border-teal-700"
				/>
			</div>

			<button
				type="submit"
				disabled={submitting}
				class="min-h-11 w-full cursor-pointer rounded-md bg-teal-700 px-4 py-2 text-sm font-semibold text-white hover:bg-teal-800 disabled:cursor-not-allowed disabled:opacity-60"
			>
				{submitting ? "Membuat admin…" : "Buat Admin & Lanjutkan"}
			</button>
		</form>
	{/if}
</div>
