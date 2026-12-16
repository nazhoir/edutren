<script lang="ts">
	// Aktivasi akun undangan: token sekali pakai 7 hari → atur kata sandi (kekuatan) → selesai; token kedaluwarsa/terpakai.
	import { page } from "$app/state";
	import Banner from "../../../lib/demo/ui/Banner.svelte";
	import Button from "../../../lib/demo/ui/Button.svelte";
	import Progress from "../../../lib/demo/ui/Progress.svelte";

	const tokenState = $derived(page.url.searchParams.get("token") === "kedaluwarsa" ? "expired" : page.url.searchParams.get("token") === "terpakai" ? "used" : "valid");
	let password = $state("");
	let confirm = $state("");
	let done = $state(false);
	let error = $state("");
	const score = $derived([password.length >= 10, /[a-z]/.test(password) && /[A-Z]/.test(password), /\d/.test(password), /[^A-Za-z0-9]/.test(password)].filter(Boolean).length);

	function submit(e: SubmitEvent) {
		e.preventDefault();
		error = "";
		if (password.length < 10) return (error = "Minimal 10 karakter.");
		if (score < 3) return (error = "Kata sandi terlalu lemah: gabungkan huruf besar/kecil, angka, atau simbol.");
		if (password !== confirm) return (error = "Konfirmasi kata sandi tidak sama.");
		done = true;
	}
</script>

<svelte:head><title>Aktivasi akun · Edutren (demo)</title></svelte:head>

<div class="grid min-h-svh place-items-center px-4 py-10">
	<div class="w-full max-w-sm">
		<a href="/demo" class="text-2xl font-bold tracking-tight text-teal-800">Edutren</a>
		<section class="mt-6 space-y-4 rounded-xl border border-slate-200 bg-white p-6">
			<h1 class="text-lg font-semibold">Aktivasi akun</h1>
			{#if tokenState === "expired"}
				<Banner tone="warning" title="Tautan kedaluwarsa">Tautan aktivasi berlaku 7 hari. Minta admin mengirim undangan baru.</Banner>
			{:else if tokenState === "used"}
				<Banner tone="info" title="Akun sudah aktif">Tautan ini sudah dipakai. Silakan masuk.</Banner><Button href="/demo/login" variant="primary" full>Masuk</Button>
			{:else if done}
				<Banner tone="success" title="Akun aktif">Kata sandi tersimpan. Gunakan e-mail undangan untuk masuk.</Banner><Button href="/demo/login" variant="primary" full>Masuk sekarang</Button>
			{:else}
				<p class="text-sm text-slate-600">Undangan untuk <strong>operator.baru@alhikmah.sch.id</strong> · peran Staf · SMA Al-Hikmah.</p>
				<form class="space-y-3" onsubmit={submit} novalidate>
					<label class="block text-sm"><span class="mb-1 block font-medium">Kata sandi baru</span><input type="password" autocomplete="new-password" bind:value={password} class="min-h-11 w-full rounded-md border border-slate-300 px-3" /></label>
					<Progress value={score} max={4} tone={score >= 3 ? "success" : score >= 2 ? "warning" : "danger"} label="Kekuatan: {["sangat lemah", "lemah", "cukup", "kuat", "sangat kuat"][score]}" />
					<label class="block text-sm"><span class="mb-1 block font-medium">Ulangi kata sandi</span><input type="password" autocomplete="new-password" bind:value={confirm} class="min-h-11 w-full rounded-md border border-slate-300 px-3" /></label>
					{#if error}<p class="text-sm text-rose-700" role="alert">{error}</p>{/if}
					<Button type="submit" variant="primary" full>Aktifkan akun</Button>
				</form>
			{/if}
			<p class="border-t border-slate-100 pt-3 text-xs text-slate-500">Kondisi lain: <a class="text-teal-800 hover:underline" href="/demo/activate?token=kedaluwarsa">kedaluwarsa</a> · <a class="text-teal-800 hover:underline" href="/demo/activate?token=terpakai">sudah dipakai</a> · <a class="text-teal-800 hover:underline" href="/demo/activate">berlaku</a></p>
		</section>
	</div>
</div>
