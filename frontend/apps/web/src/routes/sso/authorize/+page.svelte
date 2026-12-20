<script lang="ts">
// Jembatan SSO dari aplikasi mobile. Halaman ini memakai sesi web
// (cookie HttpOnly lewat proksi) untuk membuat kode otorisasi, lalu
// mengalihkan kembali ke skema aplikasi. Tidak ada token di URL.

import { onMount } from "svelte";
import { session } from "#lib";
import { page } from "$app/state";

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

	try {
		const body = await session.client.ssoAuthorize(query.toString());
		if (!body?.code) {
			failed = true;
			message = "Gagal membuat kode otorisasi.";
			return;
		}
		const target = new URL(redirectUri);
		target.searchParams.set("code", body.code);
		if (body.state) target.searchParams.set("state", body.state);
		window.location.replace(target.toString());
	} catch (error) {
		if (
			error &&
			typeof error === "object" &&
			"status" in error &&
			(error as { status: number }).status === 401
		) {
			const next = `${page.url.pathname}${page.url.search}`;
			window.location.replace(`/login?next=${encodeURIComponent(next)}`);
			return;
		}
		failed = true;
		message =
			error instanceof Error ? error.message : "Gagal membuat kode otorisasi.";
	}
});
</script>
