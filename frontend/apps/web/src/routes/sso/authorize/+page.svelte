<script lang="ts">
// SSO bridge from the mobile app. This page uses the web session
// (the HttpOnly cookie through the proxy) to create an authorization code, then
// redirects back to the app scheme. There is no token in the URL.

import { onMount } from "svelte";
import { session } from "#lib";
import { page } from "$app/state";

let message = $state("Menghubungkan ke aplikasi…");
let failed = $state(false);

// Only Edutren app schemes may be targeted (prevents open redirects).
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
