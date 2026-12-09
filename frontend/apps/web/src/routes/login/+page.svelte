<script lang="ts">
	import { goto } from "$app/navigation";
	import { onMount } from "svelte";
	import { PostrenApiError } from "@postren/api-client";
	import { loginSchema } from "@postren/schemas";
	import { ErrorState } from "@postren/ui";
	import { session } from "#lib";

	let identifier = $state("");
	let password = $state("");
	let errorMessage = $state<string | null>(null);
	let submitting = $state(false);

	// Instalasi baru tanpa admin langsung diarahkan ke penyiapan awal.
	onMount(async () => {
		try {
			const status = await session.client.setupStatus();
			if (status.needs_setup) {
				await goto("/setup");
			}
		} catch {
			// Server belum siap: biarkan halaman login tampil.
		}
	});

	async function handleSubmit(event: SubmitEvent) {
		event.preventDefault();
		errorMessage = null;

		const parsed = loginSchema.safeParse({ identifier, password });
		if (!parsed.success) {
			errorMessage = parsed.error.issues[0]?.message ?? "Input tidak valid.";
			return;
		}

		submitting = true;
		try {
			const res = await session.client.login(parsed.data);
			session.setTokens(res.access_token, res.refresh_token);
			await session.hydrate();
			await goto(res.available_contexts.length > 0 ? "/apps" : "/onboarding");
		} catch (err) {
			errorMessage =
				err instanceof PostrenApiError
					? err.message
					: "Gagal terhubung ke server.";
		} finally {
			submitting = false;
		}
	}
</script>

<svelte:head>
	<title>Masuk | Postren</title>
</svelte:head>

<div class="mx-auto max-w-md rounded-xl border border-slate-200 bg-white p-6 md:p-8">
	<h1 class="text-xl font-bold text-slate-900">Masuk ke Postren</h1>
	<p class="mt-1 text-sm text-slate-600">Gunakan satu akun untuk Yayasan, Lembaga, maupun Portal Wali.</p>

	{#if errorMessage}
		<div class="mt-4">
			<ErrorState title="Login Gagal" message={errorMessage} />
		</div>
	{/if}

	<form onsubmit={handleSubmit} class="mt-5 space-y-4">
		<div>
			<label for="login-identifier" class="block text-sm font-medium text-slate-800">
				Email atau Nomor HP
			</label>
			<input
				id="login-identifier"
				type="text"
				bind:value={identifier}
				required
				class="mt-1 block min-h-11 w-full rounded-md border border-slate-300 px-3 py-2 text-sm text-slate-900 focus:border-teal-700"
			/>
		</div>

		<div>
			<label for="login-password" class="block text-sm font-medium text-slate-800">
				Kata Sandi
			</label>
			<input
				id="login-password"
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
			{submitting ? "Memproses..." : "Masuk"}
		</button>
	</form>

	<p class="mt-4 text-center text-sm text-slate-600">
		Punya undangan? <a href="/activate" class="font-semibold text-teal-700 hover:underline">Aktivasi akun</a>
	</p>
</div>
