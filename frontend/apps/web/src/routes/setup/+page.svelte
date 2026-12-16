<script lang="ts">
	// Setup awal instans — selaras dengan `/demo/setup`.
	import { onMount } from "svelte";
	import { goto } from "$app/navigation";
	import { PostrenApiError } from "@postren/api-client";
	import { setupSchema } from "@postren/schemas";
	import Banner from "../../lib/demo/ui/Banner.svelte";
	import Button from "../../lib/demo/ui/Button.svelte";
	import Icon from "../../lib/demo/ui/Icon.svelte";
	import Progress from "../../lib/demo/ui/Progress.svelte";
	import { session } from "#lib";

	const STEPS = ["Admin instans", "Ruang kerja", "Modul", "Domain"];

	let fullName = $state("");
	let nik = $state("");
	let email = $state("");
	let password = $state("");
	let show = $state(false);
	let errorMessage = $state<string | null>(null);
	let checking = $state(true);
	let submitting = $state(false);

	const score = $derived(
		[
			password.length >= 8,
			/[a-z]/.test(password) && /[A-Z]/.test(password),
			/\d/.test(password),
			/[^A-Za-z0-9]/.test(password),
		].filter(Boolean).length,
	);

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
			full_name: fullName.trim(),
			nik: nik.trim(),
			email: email.trim(),
			password,
		});
		if (!parsed.success) {
			errorMessage = parsed.error.issues[0]?.message ?? "Periksa kembali isian formulir.";
			return;
		}

		submitting = true;
		try {
			await session.client.setup(parsed.data);
			await session.hydrate();
			await goto("/onboarding");
		} catch (err) {
			errorMessage = err instanceof PostrenApiError ? err.message : "Gagal terhubung ke server.";
		} finally {
			submitting = false;
		}
	}
</script>

<svelte:head>
	<title>Penyiapan awal · Postren</title>
</svelte:head>

<div class="mx-auto max-w-2xl px-4 py-10">
	<a href="/" class="text-2xl font-bold tracking-tight text-teal-800">Postren</a>
	<ol class="mt-6 grid grid-cols-4 gap-1.5 text-xs" aria-label="Langkah penyiapan">
		{#each STEPS as s, i}
			<li
				class="rounded px-2 py-2 text-center {i === 0
					? 'bg-teal-700 font-semibold text-white'
					: 'bg-slate-100 text-slate-500'}"
				aria-current={i === 0 ? "step" : undefined}
			>
				{s}
			</li>
		{/each}
	</ol>

	<section class="mt-5 rounded-xl border border-slate-200 bg-white p-6">
		<h1 class="text-lg font-semibold text-slate-900">Buat admin instans pertama</h1>
		<p class="mt-1 text-sm text-slate-600">
			Hanya dilakukan sekali pada instalasi baru. Setelah akun dibuat, Anda akan diarahkan memilih bentuk ruang kerja (Yayasan atau lembaga mandiri).
		</p>

		{#if checking}
			<p class="mt-6 text-sm text-slate-500">Memeriksa status instalasi…</p>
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
						class="min-h-11 w-full rounded-md border border-slate-300 px-3 text-sm text-slate-900 focus:border-teal-700"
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
						class="min-h-11 w-full rounded-md border border-slate-300 px-3 font-mono text-sm text-slate-900 focus:border-teal-700"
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
						class="min-h-11 w-full rounded-md border border-slate-300 px-3 text-sm text-slate-900 focus:border-teal-700"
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
