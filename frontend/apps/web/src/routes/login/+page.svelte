<script lang="ts">
	// Halaman Masuk aplikasi nyata — selaras dengan `/demo/login`:
	// tata letak terpusat, tombol tampil/sembunyi sandi, deteksi 429 terkunci, sesi berakhir,
	// dan pemilih ruang kerja/penugasan bila akun memiliki >1 keanggotaan.
	import { goto } from "$app/navigation";
	import { page } from "$app/state";
	import { onMount } from "svelte";
	import { type ContextMembership, EdutrenApiError } from "@edutren/api-client";
	import { loginSchema } from "@edutren/schemas";
	import { roleByCode } from "../../lib/demo/core/permissions";
	import Banner from "../../lib/demo/ui/Banner.svelte";
	import Button from "../../lib/demo/ui/Button.svelte";
	import Icon from "../../lib/demo/ui/Icon.svelte";
	import { session } from "#lib";

	let identifier = $state("");
	let password = $state("");
	let show = $state(false);
	let submitting = $state(false);
	let error = $state<{ tone: "danger" | "warning"; title: string; text: string } | null>(null);
	let contexts = $state<ContextMembership[] | null>(null);
	// T-242: tombol IdP eksternal (Google/Microsoft) yang aktif untuk Host ini.
	let providers = $state<{ provider: string; label: string }[]>([]);
	// T-234: merek ruang kerja pemilik domain ini (nama tampilan + warna aksen).
	let brand = $state<{ display_name: string; primary_color: string } | null>(null);
	// T-246: langkah MFA setelah kata sandi diterima.
	let mfaChallenge = $state<string | null>(null);
	let mfaEnrollmentRequired = $state(false);
	let mfaSecret = $state<string | null>(null);
	let mfaRecovery = $state<string[]>([]);
	let mfaCode = $state("");

	const expired = $derived(
		page.url.searchParams.get("sesi") === "habis" || page.url.searchParams.get("expired") === "1",
	);
	const next = $derived(page.url.searchParams.get("next"));

	function landingForRole(roleCode?: string | null): string {
		if (next && next.startsWith("/") && !next.startsWith("//")) return next;
		const r = (roleCode ?? "").toUpperCase();
		if (r === "TEACHER" || r === "GURU") return "/teacher";
		if (r === "STUDENT" || r === "SISWA") return "/student";
		if (r === "GUARDIAN" || r === "WALI") return "/guardian";
		return "/";
	}

	onMount(async () => {
		if (expired) {
			session.logout();
		}
		// T-242: callback IdP mengalihkan ke sini dengan tiket sekali pakai.
		const ticket = page.url.searchParams.get("ticket");
		if (ticket) {
			submitting = true;
			try {
				const response = await fetch("/api/v1/public/sso/upstreams/redeem", {
					method: "POST",
					headers: { "content-type": "application/json" },
					body: JSON.stringify({ ticket }),
				});
				if (!response.ok) {
					const body = (await response.json().catch(() => null)) as {
						error?: { message?: string };
					} | null;
					throw new Error(body?.error?.message ?? "Tiket login tidak sah.");
				}
				await session.hydrate();
				await goto(landingForRole(session.activeContext?.role_code));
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
			// Server belum siap: tetap tampilkan form masuk.
		}
		// Provider hanya muncul bila admin mengaktifkannya untuk ruang kerja Host ini.
		try {
			const response = await fetch(
				`/api/v1/public/sso/upstreams?host=${encodeURIComponent(page.url.hostname)}`,
			);
			const body = (await response.json()) as {
				data?: { provider: string; label: string }[];
			};
			providers = body.data ?? [];
		} catch {
			providers = [];
		}
		// Merek hanya bila Host terikat domain ruang kerja; dibersihkan bila tidak valid.
		try {
			const response = await fetch(
				`/api/v1/public/host-context?host=${encodeURIComponent(page.url.hostname)}&path=${encodeURIComponent(page.url.pathname)}`,
			);
			const body = (await response.json()) as {
				data?: { brand?: { display_name: string; primary_color: string } | null };
			};
			const found = body.data?.brand ?? null;
			brand = found && /^#[0-9a-fA-F]{6}$/.test(found.primary_color) ? found : null;
		} catch {
			brand = null;
		}
	});

	async function chooseContext(ctx: ContextMembership) {
		submitting = true;
		try {
			await session.switchContext(ctx.id);
			await goto(landingForRole(ctx.role_code));
		} catch (err) {
			error = {
				tone: "danger",
				title: "Gagal memilih ruang kerja",
				text: err instanceof EdutrenApiError ? err.message : "Tidak dapat beralih ruang kerja.",
			};
			contexts = null;
		} finally {
			submitting = false;
		}
	}

	// T-242: ambil URL otorisasi penyedia lalu serahkan ke browser.
	async function startUpstream(provider: string) {
		error = null;
		try {
			const response = await fetch(
				`/api/v1/public/sso/upstream/${encodeURIComponent(provider)}/start?host=${encodeURIComponent(page.url.hostname)}`,
			);
			const body = (await response.json().catch(() => null)) as {
				data?: { authorize_url?: string };
				error?: { message?: string };
			} | null;
			if (!response.ok || !body?.data?.authorize_url) {
				throw new Error(body?.error?.message ?? "Penyedia identitas tidak tersedia.");
			}
			window.location.assign(body.data.authorize_url);
		} catch (err) {
			error = {
				tone: "danger",
				title: "Gagal memulai login penyedia",
				text: err instanceof Error ? err.message : "Tidak dapat menghubungi penyedia identitas.",
			};
		}
	}

	// T-246: minta rahasia TOTP + kode pemulihan, lalu tampilkan sekali.
	async function startEnroll() {
		if (!mfaChallenge) return;
		error = null;
		submitting = true;
		try {
			const response = await fetch("/api/v1/auth/mfa/enroll", {
				method: "POST",
				headers: { "content-type": "application/json" },
				body: JSON.stringify({ challenge: mfaChallenge }),
			});
			const body = (await response.json().catch(() => null)) as {
				data?: { secret?: string; recovery_codes?: string[] };
				error?: { message?: string };
			} | null;
			if (!response.ok || !body?.data?.secret) {
				throw new Error(body?.error?.message ?? "Tidak dapat memulai pendaftaran MFA.");
			}
			mfaSecret = body.data.secret;
			mfaRecovery = body.data.recovery_codes ?? [];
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
			const response = await fetch("/api/v1/auth/mfa/verify", {
				method: "POST",
				headers: { "content-type": "application/json" },
				body: JSON.stringify({ challenge: mfaChallenge, code: mfaCode.trim() }),
			});
			const body = (await response.json().catch(() => null)) as {
				data?: {
					available_contexts?: ContextMembership[];
					active_context?: ContextMembership | null;
				};
				error?: { message?: string };
			} | null;
			if (!response.ok) {
				throw new Error(body?.error?.message ?? "Kode MFA salah.");
			}
			const available = body?.data?.available_contexts ?? [];
			mfaChallenge = null;
			await session.hydrate();
			if (available.length > 1) {
				contexts = available;
				return;
			}
			if (available.length === 0) {
				await goto("/onboarding");
				return;
			}
			await goto(landingForRole(body?.data?.active_context?.role_code ?? available[0]?.role_code));
		} catch (err) {
			error = {
				tone: "danger",
				title: "Verifikasi MFA gagal",
				text: err instanceof Error ? err.message : "Kode MFA salah.",
			};
		} finally {
			submitting = false;
		}
	}

	async function handleSubmit(event: SubmitEvent) {		event.preventDefault();
		error = null;

		const parsed = loginSchema.safeParse({ identifier: identifier.trim(), password });
		if (!parsed.success) {
			error = {
				tone: "danger",
				title: "Lengkapi isian",
				text: parsed.error.issues[0]?.message ?? "Periksa kembali e-mail dan kata sandi.",
			};
			return;
		}

		submitting = true;
		try {
			const res = await session.client.login(parsed.data);
			// T-246: kata sandi benar tetapi MFA belum selesai.
			if (res.mfa_challenge) {
				mfaChallenge = res.mfa_challenge;
				mfaEnrollmentRequired = res.mfa_enrollment_required ?? false;
				return;
			}
			await session.hydrate();
			if (res.available_contexts.length > 1) {
				contexts = res.available_contexts;
				return;
			}
			if (res.available_contexts.length === 0) {
				await goto("/onboarding");
				return;
			}
			await goto(landingForRole(res.active_context?.role_code ?? res.available_contexts[0]?.role_code));
		} catch (err) {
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
	<title>Masuk · Edutren</title>
</svelte:head>

<div class="grid min-h-svh place-items-center px-4 py-10">
	<div class="w-full max-w-sm">
		<div class="flex items-center justify-between">
			<a href="/" class="text-2xl font-bold tracking-tight text-teal-800">Edutren</a>
			<a href="/public" class="text-xs font-medium text-slate-500 hover:text-teal-800">Situs publik</a>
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
					onclick={() => {
						contexts = null;
						session.logout();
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
								class="min-h-11 w-full rounded-md border border-slate-300 px-3 text-sm text-slate-900 focus:border-teal-700"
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

				{#if session.authenticated && !expired}
					<Banner tone="info" title="Sesi aktif">
						Anda sudah masuk sebagai {session.userName ?? "Pengguna"}.
						<a class="font-semibold underline" href="/">Buka beranda</a> atau
						<button type="button" class="font-semibold underline" onclick={() => session.logout()}>keluar</button>.
					</Banner>
				{/if}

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
						class="min-h-11 w-full rounded-md border border-slate-300 px-3 text-sm text-slate-900 focus:border-teal-700"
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
	</div>
</div>
