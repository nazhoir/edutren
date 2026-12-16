<script lang="ts">
	// T-243: jembatan SSO dari aplikasi mobile. Halaman ini memakai sesi web
	// (cookie HttpOnly lewat proksi) untuk membuat kode otorisasi, lalu
	// mengalihkan kembali ke skema aplikasi. Tidak ada token di URL.
	import { page } from "$app/state";
	import { onMount } from "svelte";

	let message = $state("Menghubungkan ke aplikasi…");
	let failed = $state(false);

	// Hanya skema aplikasi Edutren yang boleh dituju (cegah open redirect).
	const NATIVE = /^edutren(-[a-z0-9-]+)?:\/\//;

	onMount(async () => {
		const params = page.url.searchParams;
		const redirectUri = params.get("redirect_uri") ?? "";
		if (!NATIVE.test(redirectUri)) {
			failed = true;
			message = "redirect_uri tidak sah.";
			return;
		}
		const query = new URLSearchParams();
		for (const key of [
			"client_id",
			"response_type",
			"code_challenge",
			"code_challenge_method",
			"scope",
			"state",
			"nonce",
		]) {
			const value = params.get(key);
			if (value) query.set(key, value);
		}
		query.set("redirect_uri", redirectUri);

		const response = await fetch(`/api/v1/sso/authorize?${query.toString()}`).catch(() => null);
		const body = (await response?.json().catch(() => null)) as
			| { data?: { code?: string; state?: string }; error?: { message?: string } }
			| null;
		if (!response?.ok || !body?.data?.code) {
			if (response?.status === 401) {
				const next = `${page.url.pathname}${page.url.search}`;
				window.location.replace(`/login?next=${encodeURIComponent(next)}`);
				return;
			}
			failed = true;
			message = body?.error?.message ?? "Gagal membuat kode otorisasi.";
			return;
		}
		const target = new URL(redirectUri);
		target.searchParams.set("code", body.data.code);
		if (body.data.state) target.searchParams.set("state", body.data.state);
		window.location.replace(target.toString());
	});
</script>

<div class="grid min-h-svh place-items-center bg-slate-50 p-6">
	<p class="text-sm" class:text-red-600={failed} class:text-slate-500={!failed}>{message}</p>
</div>
