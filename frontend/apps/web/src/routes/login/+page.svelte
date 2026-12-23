<script lang="ts">
import { controlClass } from "../../lib/shared/ui/form/control";
import Logo from "../../lib/shared/ui/Logo.svelte";
import PoweredByEdutren from "../../lib/shared/ui/PoweredByEdutren.svelte";
import ThemeToggle from "../../lib/shared/ui/ThemeToggle.svelte";
// The real app's Sign In page:
// a centered layout, show/hide password button, 429 lockout detection, session ended,
// and the workspace/assignment picker when the account has >1 memberships.

import { type ContextMembership, EdutrenApiError } from "@edutren/api-client";
import { loginSchema } from "@edutren/schemas";
import { onDestroy, onMount } from "svelte";
import { session } from "#lib";
import { goto } from "$app/navigation";
import { page } from "$app/state";
import { landingAfterAuth } from "../../lib/app/routes";
import { brandImageUrl, type HostBrand } from "../../lib/public";
import { roleByCode } from "../../lib/shared/core/permissions";
import Banner from "../../lib/shared/ui/Banner.svelte";
import Button from "../../lib/shared/ui/Button.svelte";
import Icon from "../../lib/shared/ui/Icon.svelte";

let identifier = $state("");
let password = $state("");
let show = $state(false);
let submitting = $state(false);
let error = $state<{
	tone: "danger" | "warning";
	title: string;
	text: string;
} | null>(null);
let contexts = $state<ContextMembership[] | null>(null);
// External IdP buttons (Google/Microsoft) enabled for this Host.
let providers = $state<{ provider: string; label: string }[]>([]);
// Brand of the workspace that owns this domain (display name + accent color).
let brand = $state<HostBrand | null>(null);
// MFA step after the password is accepted.
let mfaChallenge = $state<string | null>(null);
let mfaEnrollmentRequired = $state(false);
let mfaSecret = $state<string | null>(null);
let mfaRecovery = $state<string[]>([]);
let mfaCode = $state("");

const expired = $derived(
	page.url.searchParams.get("sesi") === "habis" ||
		page.url.searchParams.get("expired") === "1",
);
const next = $derived(page.url.searchParams.get("next"));

// Where to go after signing in: a safe `next` that fits the context area, or the area
// home (admin `/`, `/teacher`, `/student`, `/guardian`, PPDB status). The same rules
// are used by the server/client guards (`lib/app/routes.ts`).
function landing(
	active: ContextMembership | null | undefined,
	availableCount: number,
): string {
	return landingAfterAuth({ next, active: active ?? null, availableCount });
}

// While this page's flow is running (workspace picker, MFA), the client guard
// does not redirect; the page decides where to go itself.
async function finish(target: string) {
	try {
		await goto(target, { replaceState: true });
	} finally {
		session.authFlow = false;
	}
}

onDestroy(() => {
	session.authFlow = false;
});

onMount(async () => {
	// The IdP callback redirects here with a one-time ticket.
	const ticket = page.url.searchParams.get("ticket");
	if (expired && !ticket) {
		await session.logout();
	}
	if (ticket) {
		submitting = true;
		try {
			await session.client.publicSsoRedeem(ticket);
			await session.hydrate();
			await goto(
				landing(session.activeContext, session.availableContexts.length),
				{
					replaceState: true,
				},
			);
			return;
		} catch (err) {
			error = {
				tone: "danger",
				title: "Gagal masuk lewat penyedia identitas",
				text: err instanceof Error ? err.message : "Tiket login tidak sah.",
			};
		} finally {
			submitting = false;
		}
	}
	try {
		const status = await session.client.setupStatus();
		if (status.needs_setup) {
			await goto("/setup");
		}
	} catch {
		// The server is not ready yet: still show the sign-in form.
	}
	// Providers only appear when the admin enables them for this Host's workspace.
	try {
		providers = await session.client.publicSsoUpstreams(page.url.hostname);
	} catch {
		providers = [];
	}
	// The brand only when the Host is bound to a workspace domain; cleared when invalid.
	try {
		const data = (await session.client.publicHostContext(
			page.url.hostname,
			page.url.pathname,
		)) as { brand?: HostBrand | null };
		const found = data?.brand ?? null;
		brand =
			found && /^#[0-9a-fA-F]{6}$/.test(found.primary_color) ? found : null;
	} catch {
		brand = null;
	}
});

async function chooseContext(ctx: ContextMembership) {
	submitting = true;
	try {
		await session.switchContext(ctx.id);
		await finish(landing(ctx, session.availableContexts.length));
	} catch (err) {
		error = {
			tone: "danger",
			title: "Gagal memilih ruang kerja",
			text:
				err instanceof EdutrenApiError
					? err.message
					: "Tidak dapat beralih ruang kerja.",
		};
		contexts = null;
	} finally {
		submitting = false;
	}
}

// Get the provider's authorization URL, then hand it to the browser.
async function startUpstream(provider: string) {
	error = null;
	try {
		const body = await session.client.publicSsoStart(
			provider,
			page.url.hostname,
		);
		if (!body?.authorize_url) {
			throw new Error("Penyedia identitas tidak tersedia.");
		}
		const target = new URL(body.authorize_url);
		if (target.protocol !== "https:" && target.protocol !== "http:") {
			throw new Error("Alamat penyedia identitas tidak aman.");
		}
		window.location.assign(target.href);
	} catch (err) {
		error = {
			tone: "danger",
			title: "Gagal memulai login penyedia",
			text:
				err instanceof Error
					? err.message
					: "Tidak dapat menghubungi penyedia identitas.",
		};
	}
}

// Request the TOTP secret + recovery codes, then show them once.
async function startEnroll() {
	if (!mfaChallenge) return;
	error = null;
	submitting = true;
	try {
		const data = await session.client.mfaEnroll({ challenge: mfaChallenge });
		if (!data?.secret) {
			throw new Error("Tidak dapat memulai pendaftaran MFA.");
		}
		mfaSecret = data.secret;
		mfaRecovery = data.recovery_codes ?? [];
	} catch (err) {
		error = {
			tone: "danger",
			title: "Gagal menyiapkan MFA",
			text: err instanceof Error ? err.message : "Coba lagi.",
		};
	} finally {
		submitting = false;
	}
}

async function submitMfa(event: SubmitEvent) {
	event.preventDefault();
	if (!mfaChallenge) return;
	error = null;
	submitting = true;
	try {
		const data = await session.client.mfaVerify({
			challenge: mfaChallenge,
			code: mfaCode.trim(),
		});
		const available = data.available_contexts ?? [];
		mfaChallenge = null;
		session.authFlow = true;
		await session.hydrate();
		if (available.length > 1) {
			contexts = available;
			return;
		}
		await finish(
			landing(data.active_context ?? available[0], available.length),
		);
	} catch (err) {
		session.authFlow = false;
		error = {
			tone: "danger",
			title: "Verifikasi MFA gagal",
			text: err instanceof Error ? err.message : "Kode MFA salah.",
		};
	} finally {
		submitting = false;
	}
}

async function handleSubmit(event: SubmitEvent) {
	event.preventDefault();
	error = null;

	const parsed = loginSchema.safeParse({
		identifier: identifier.trim(),
		password,
	});
	if (!parsed.success) {
		error = {
			tone: "danger",
			title: "Lengkapi isian",
			text:
				parsed.error.issues[0]?.message ??
				"Periksa kembali e-mail dan kata sandi.",
		};
		return;
	}

	submitting = true;
	session.authFlow = true;
	try {
		const res = await session.client.login(parsed.data);
		// The password is correct but MFA is not done yet.
		if (res.mfa_challenge) {
			mfaChallenge = res.mfa_challenge;
			mfaEnrollmentRequired = res.mfa_enrollment_required ?? false;
			session.authFlow = false;
			return;
		}
		await session.hydrate();
		if (res.available_contexts.length > 1) {
			contexts = res.available_contexts;
			return;
		}
		await finish(
			landing(
				res.active_context ?? res.available_contexts[0],
				res.available_contexts.length,
			),
		);
	} catch (err) {
		session.authFlow = false;
		if (err instanceof EdutrenApiError) {
			const locked = err.status === 429;
			error = {
				tone: locked ? "warning" : "danger",
				title: locked ? "Akun terkunci sementara" : "Gagal masuk",
				text: err.message,
			};
		} else {
			error = {
				tone: "danger",
				title: "Koneksi gagal",
				text: "Tidak dapat terhubung ke server Edutren.",
			};
		}
	} finally {
		submitting = false;
	}
}
</script>

<svelte:head>
	<title>Masuk · {brand?.display_name ?? "Edutren"}</title>
</svelte:head>

<div class="grid min-h-svh place-items-center px-4 py-10">
	<div class="w-full max-w-sm">
		<div class="flex items-center justify-between">
			{#if brand?.logo_path}
				<a href="/" class="inline-flex shrink-0 items-center" aria-label="{brand.display_name}, beranda">
					<img src={brandImageUrl(brand.logo_path)} alt="" width="56" height="56" class="size-14 object-contain" />
				</a>
			{:else}
				<a href="/" class="inline-flex shrink-0 items-center" aria-label="Edutren, beranda"><Logo class="h-9 w-auto" /></a>
			{/if}
			<div class="flex items-center gap-1">
				<a href="/verify" class="text-xs font-medium text-slate-500 hover:text-teal-800">Verifikasi dokumen</a>
				<ThemeToggle />
			</div>
		</div>

		{#if contexts}
			<section class="mt-6 rounded-xl border border-slate-200 bg-white p-6">
				<h1 class="text-lg font-semibold text-slate-900">Pilih ruang kerja</h1>
				<p class="mt-1 text-sm text-slate-600">Akun Anda terdaftar di beberapa lembaga atau peran.</p>
				<ul class="mt-4 space-y-2">
					{#each contexts as c (c.id)}
						<li>
							<button
								type="button"
								disabled={submitting}
								class="flex min-h-12 w-full items-center justify-between gap-2 rounded-lg border border-slate-200 px-3 py-2 text-left text-sm hover:border-teal-400 disabled:opacity-60"
								onclick={() => void chooseContext(c)}
							>
								<span class="min-w-0">
									<span class="block truncate font-medium text-slate-900">{c.workspace_name}</span>
									<span class="block truncate text-xs text-slate-500">{roleByCode(c.role_code).label}</span>
								</span>
								<Icon name="arrow-right" size={16} class="text-slate-400" />
							</button>
						</li>
					{/each}
				</ul>
				<button
					type="button"
					class="mt-4 text-sm text-teal-800 hover:underline"
					onclick={async () => {
						contexts = null;
						await session.logout();
						session.authFlow = false;
					}}
				>
					Masuk dengan akun lain
				</button>
			</section>
		{:else if mfaChallenge}
			<section class="mt-6 space-y-4 rounded-xl border border-slate-200 bg-white p-6">
				<div>
					<h1 class="text-lg font-semibold text-slate-900">Verifikasi dua langkah</h1>
					<p class="mt-0.5 text-xs text-slate-500">
						{#if mfaEnrollmentRequired && !mfaSecret}
							Peran Anda mewajibkan verifikasi dua langkah. Siapkan aplikasi autentikator (Google
							Authenticator, Authy, atau sejenisnya) lebih dulu.
						{:else if mfaSecret}
							Masukkan kunci di bawah ke aplikasi autentikator, lalu isi kode 6 digit yang muncul.
						{:else}
							Masukkan kode 6 digit dari aplikasi autentikator, atau kode pemulihan Anda.
						{/if}
					</p>
				</div>

				{#if mfaSecret}
					<div class="space-y-2 rounded-lg bg-slate-50 p-3 text-xs text-slate-700">
						<p class="font-mono break-all">{mfaSecret}</p>
						{#if mfaRecovery.length > 0}
							<p class="font-medium">Kode pemulihan (simpan sekarang, hanya tampil sekali):</p>
							<p class="font-mono break-all">{mfaRecovery.join(" · ")}</p>
						{/if}
					</div>
				{/if}

				{#if mfaEnrollmentRequired && !mfaSecret}
					<Button type="button" variant="primary" full loading={submitting} onclick={startEnroll}>
						Siapkan aplikasi autentikator
					</Button>
				{:else}
					<form class="space-y-3" onsubmit={submitMfa} novalidate>
						<label class="block text-sm">
							<span class="mb-1 block font-medium text-slate-800">Kode verifikasi</span>
							<input
								id="login-mfa-code"
								type="text"
								inputmode="numeric"
								autocomplete="one-time-code"
								bind:value={mfaCode}
								required
							 class={controlClass}
							/>
						</label>
						<Button type="submit" variant="primary" full loading={submitting}>Verifikasi</Button>
					</form>
				{/if}

				<button
					type="button"
					class="text-xs font-medium text-slate-500 hover:text-teal-800"
					onclick={() => {
						mfaChallenge = null;
						mfaSecret = null;
						mfaRecovery = [];
						mfaCode = "";
					}}
				>
					Kembali ke formulir masuk
				</button>
			</section>
		{:else}
			<form class="mt-6 space-y-4 rounded-xl border border-slate-200 bg-white p-6" onsubmit={handleSubmit} novalidate>
				<div>
					{#if brand}
						<div class="mb-2 h-1 w-10 rounded-full" style:background-color={brand.primary_color}></div>
						<p class="mb-1 text-xs font-semibold tracking-wide text-slate-600 uppercase">
							{brand.display_name}
						</p>
					{/if}
					<h1 class="text-lg font-semibold text-slate-900">Masuk</h1>
					<p class="mt-0.5 text-xs text-slate-500">Satu akun untuk Yayasan, Lembaga, Ruang Guru, dan Portal.</p>
				</div>

				{#if expired}
					<Banner tone="info" title="Sesi berakhir">Demi keamanan, silakan masuk kembali.</Banner>
				{/if}

				<label class="block text-sm">
					<span class="mb-1 block font-medium text-slate-800">E-mail atau Nomor HP</span>
					<input
						id="login-identifier"
						type="text"
						autocomplete="username"
						bind:value={identifier}
						placeholder="nama@lembaga.sch.id"
						required
					 class={controlClass}
					/>
				</label>

				<label class="block text-sm">
					<span class="mb-1 block font-medium text-slate-800">Kata sandi</span>
					<span class="flex">
						<input
							id="login-password"
							type={show ? "text" : "password"}
							autocomplete="current-password"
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

				{#if error}
					<Banner tone={error.tone} title={error.title}>{error.text}</Banner>
				{/if}

				<Button type="submit" variant="primary" full loading={submitting}>Masuk</Button>

				{#if providers.length > 0}
					<div class="space-y-2 border-t border-slate-100 pt-3">
						{#each providers as p (p.provider)}
							<Button
								type="button"
								variant="secondary"
								full
								disabled={submitting}
								onclick={() =>
									void startUpstream(p.provider)}
							>
								Masuk dengan {p.label}
							</Button>
						{/each}
					</div>
				{/if}

				<p class="border-t border-slate-100 pt-3 text-center text-xs text-slate-600">
					Menerima undangan akun?
					<a href="/activate" class="font-semibold text-teal-800 hover:underline">Aktivasi akun</a>
				</p>
			</form>
		{/if}
		<footer class="mt-4">
			<PoweredByEdutren class="justify-center" />
		</footer>
	</div>
</div>
