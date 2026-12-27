<script lang="ts">
import { controlClass } from "../../lib/shared/ui/form/control";
// Workspace settings (K-51): only settings that have a reader in the backend.
// The "Setelan ruang kerja" tab uses the `/api/v1/settings` allowlist
// (notification_digest, session_timeout_minutes, maintenance_banner);
// the "Keamanan akun" tab uses `/api/v1/auth/mfa/*` (status, enroll, verify,
// disable, per-role policy). Identity/numbering/branding/payment settings
// live on their own pages and are reached through the links below.

import type {
	MfaEnrollResult,
	MfaRolePolicy,
	SettingKey,
	SettingRow,
} from "@edutren/api-client";
import { onMount } from "svelte";
import { session } from "#lib";
import { gotoLogin } from "../../lib/app/shell/navigation";
import {
	changedSettings,
	formProblem,
	SETTING_SPECS,
	type SettingDefaults,
	settingDefaults,
} from "../../lib/app/settings/settings";
import AttendanceLocationCard from "../../lib/app/settings/AttendanceLocationCard.svelte";
import BrandCard from "../../lib/app/settings/BrandCard.svelte";
import SignInProvidersCard from "../../lib/app/settings/SignInProvidersCard.svelte";
import BackupScheduleCard from "../../lib/app/settings/BackupScheduleCard.svelte";
import EmailDomainsCard from "../../lib/app/settings/EmailDomainsCard.svelte";
import Banner from "../../lib/shared/ui/Banner.svelte";
import Button from "../../lib/shared/ui/Button.svelte";
import PageHeader from "../../lib/shared/ui/PageHeader.svelte";
import Tabs from "../../lib/shared/ui/Tabs.svelte";

let tab = $state("setelan");
let loading = $state(true);
let saving = $state(false);
let error = $state<string | null>(null);
let notice = $state<string | null>(null);

// ----- Workspace settings -----
let original = $state<SettingDefaults>({
	notification_digest: false,
	session_timeout_minutes: null,
	maintenance_banner: "",
});
let current = $state<SettingDefaults>({
	notification_digest: false,
	session_timeout_minutes: null,
	maintenance_banner: "",
});
// Number inputs are stored as text so emptiness (= use the default) can be told apart from 0.
let timeoutText = $state("");
const dirtySettings = $derived(
	current.notification_digest !== original.notification_digest ||
		current.session_timeout_minutes !== original.session_timeout_minutes ||
		current.maintenance_banner.trim() !== original.maintenance_banner.trim(),
);

// ----- Account MFA & per-role policy -----
let mfaEnabled = $state(false);
let mfaRequired = $state(false);
let recoveryLeft = $state(0);
let policy = $state<MfaRolePolicy[]>([]);
let originalPolicy = $state<Record<string, boolean>>({});
let policyDirty = $state(false);
let enroll = $state<MfaEnrollResult | null>(null);
let verifyCode = $state("");
let disablePassword = $state("");
let disableCode = $state("");
let mfaBusy = $state(false);
let mfaError = $state<string | null>(null);
let mfaNotice = $state<string | null>(null);

function applyRows(rows: SettingRow[]) {
	// Only keys still recognized are read; old keys are ignored.
	const known = rows.filter((row) =>
		SETTING_SPECS.some((spec) => spec.key === row.setting_key),
	);
	const loaded = settingDefaults(known);
	original = { ...loaded };
	current = { ...loaded };
	timeoutText =
		loaded.session_timeout_minutes === null
			? ""
			: String(loaded.session_timeout_minutes);
}

async function load() {
	if (!session.hasSession()) {
		await gotoLogin();
		return;
	}
	loading = true;
	error = null;
	try {
		const [rows, status, policyRows] = await Promise.allSettled([
			session.client.listSettings(),
			session.client.mfaStatus(),
			session.client.mfaPolicy(),
		]);
		if (rows.status === "fulfilled") applyRows(rows.value);
		else throw rows.reason;
		if (status.status === "fulfilled") {
			mfaEnabled = status.value.enabled;
			mfaRequired = status.value.required_by_policy;
			recoveryLeft = status.value.recovery_codes_left;
		}
		if (policyRows.status === "fulfilled") {
			policy = policyRows.value;
			originalPolicy = Object.fromEntries(
				policyRows.value.map((item) => [item.role_code, item.required]),
			);
			policyDirty = false;
		} else {
			// Not a foundation/institution admin: the role policy really may not be changed.
			policy = [];
			originalPolicy = {};
		}
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal memuat pengaturan.";
	} finally {
		loading = false;
	}
}

async function saveSettings() {
	error = null;
	notice = null;
	// Sync the session limit text to the numeric state: empty = null (delete the row).
	const trimmed = timeoutText.trim();
	current.session_timeout_minutes = trimmed === "" ? null : Number(trimmed);
	const problem = formProblem(current);
	if (problem) {
		error = problem;
		return;
	}
	const changes = changedSettings(original, current);
	if (changes.length === 0) {
		notice = "Tidak ada perubahan setelan.";
		return;
	}
	saving = true;
	try {
		for (const change of changes) {
			if (change.key === "session_timeout_minutes" && change.value === null) {
				await session.client.deleteSetting(change.key as SettingKey);
			} else {
				await session.client.putSetting(change.key as SettingKey, change.value);
			}
		}
		original = { ...current };
		notice = "Setelan ruang kerja disimpan dan langsung berlaku.";
	} catch (err) {
		error = err instanceof Error ? err.message : "Gagal menyimpan pengaturan.";
	} finally {
		saving = false;
	}
}

async function startEnroll() {
	mfaError = null;
	mfaNotice = null;
	mfaBusy = true;
	try {
		enroll = await session.client.mfaEnroll({});
		verifyCode = "";
	} catch (err) {
		mfaError =
			err instanceof Error ? err.message : "Gagal memulai pendaftaran MFA.";
	} finally {
		mfaBusy = false;
	}
}

async function confirmEnroll() {
	if (!enroll) return;
	mfaError = null;
	mfaNotice = null;
	mfaBusy = true;
	try {
		await session.client.mfaVerify({ code: verifyCode.trim() });
		enroll = null;
		verifyCode = "";
		mfaNotice =
			"Verifikasi dua langkah aktif. Simpan kode pemulihan di tempat aman.";
		await session.hydrate().catch(() => undefined);
		await load();
	} catch (err) {
		mfaError = err instanceof Error ? err.message : "Kode verifikasi salah.";
	} finally {
		mfaBusy = false;
	}
}

async function disableMfa() {
	mfaError = null;
	mfaNotice = null;
	if (!disablePassword || !disableCode) {
		mfaError = "Isi kata sandi dan kode verifikasi untuk menonaktifkan MFA.";
		return;
	}
	mfaBusy = true;
	try {
		await session.client.mfaDisable({
			password: disablePassword,
			code: disableCode.trim(),
		});
		disablePassword = "";
		disableCode = "";
		mfaNotice = "Verifikasi dua langkah dinonaktifkan untuk akun ini.";
		await load();
	} catch (err) {
		mfaError = err instanceof Error ? err.message : "Gagal menonaktifkan MFA.";
	} finally {
		mfaBusy = false;
	}
}

function togglePolicy(code: string, required: boolean) {
	policy = policy.map((item) =>
		item.role_code === code ? { ...item, required } : item,
	);
	policyDirty = true;
}

async function savePolicy() {
	mfaError = null;
	mfaNotice = null;
	const changed = policy.filter(
		(item) => originalPolicy[item.role_code] !== item.required,
	);
	if (changed.length === 0) {
		policyDirty = false;
		mfaNotice = "Tidak ada perubahan kebijakan MFA.";
		return;
	}
	mfaBusy = true;
	const updated = { ...originalPolicy };
	const failed: string[] = [];
	try {
		for (const item of changed) {
			try {
				await session.client.updateMfaPolicy({
					role_code: item.role_code,
					required: item.required,
				});
				updated[item.role_code] = item.required;
			} catch {
				failed.push(item.role_code);
			}
		}
		originalPolicy = updated;
		policyDirty = failed.length > 0;
		if (failed.length > 0) {
			mfaError = `Sebagian kebijakan gagal disimpan (${failed.join(", ")}). Coba simpan ulang.`;
		} else {
			mfaNotice = "Kebijakan MFA per peran disimpan.";
		}
	} finally {
		mfaBusy = false;
	}
}

onMount(() => {
	void load();
});
</script>

<svelte:head>
	<title>Pengaturan · Edutren</title>
</svelte:head>

<PageHeader
	title="Pengaturan"
	description="Setelan yang berlaku untuk {session.activeContext?.workspace_name ?? 'ruang kerja aktif'} dan keamanan akun Anda."
	icon="settings"
	crumbs={[{ label: "Admin", href: "/" }, { label: "Pengaturan" }]}
>
	{#snippet actions()}
		{#if tab === "setelan"}
			<Button
				variant="primary"
				icon="check"
				loading={saving}
				reason={dirtySettings ? null : "Belum ada perubahan setelan."}
				onclick={() => void saveSettings()}
			>
				Simpan
			</Button>
		{:else if tab === "keamanan" && policy.length > 0}
			<Button
				variant="primary"
				icon="check"
				loading={mfaBusy}
				reason={policyDirty ? null : "Belum ada perubahan kebijakan."}
				onclick={() => void savePolicy()}
			>
				Simpan kebijakan
			</Button>
		{/if}
	{/snippet}
</PageHeader>

{#if notice}
	<div class="mb-4"><Banner tone="success">{notice}</Banner></div>
{/if}
{#if error}
	<div class="mb-4"><Banner tone="danger">{error}</Banner></div>
{/if}

<Tabs
	tabs={[
		{ key: "setelan", label: "Setelan ruang kerja" },
		{ key: "merek", label: "Merek aplikasi" },
		{ key: "cadangan", label: "Cadangan & jadwal" },
		{ key: "domain-email", label: "Domain email" },
		{ key: "keamanan", label: "Keamanan akun" },
	]}
	active={tab}
	onChange={(k) => (tab = k)}
/>

{#if loading}
	<p class="py-12 text-center text-sm text-slate-500">Memuat pengaturan…</p>
{:else if tab === "setelan"}
	<div class="space-y-4">
		<section class="rounded-lg border border-slate-200 bg-white p-5">
			{#each SETTING_SPECS as spec (spec.key)}
				<div class="border-b border-slate-100 py-4 first:pt-0 last:border-b-0 last:pb-0">
					{#if spec.kind === "BOOLEAN"}
						<label class="flex min-h-11 items-start justify-between gap-4 text-sm">
							<span>
								<span class="block font-medium text-slate-900">{spec.label}</span>
								<span class="mt-0.5 block text-xs text-slate-500">{spec.hint}</span>
							</span>
							<input
								type="checkbox"
								bind:checked={current.notification_digest}
								class="mt-1 size-4 shrink-0 accent-teal-700"
							/>
						</label>
					{:else if spec.kind === "INTEGER"}
						<label class="block text-sm">
							<span class="mb-1 block font-medium text-slate-900">{spec.label}</span>
							<input
								type="number"
								min={spec.min}
								max={spec.max}
								bind:value={timeoutText}
								placeholder="Pakai bawaan ({spec.min}–{spec.max} menit)"
								class="min-h-11 w-full max-w-xs rounded-md border border-slate-300 px-3 text-sm sm:w-56"
							/>
							<span class="mt-1 block text-xs text-slate-500">{spec.hint}</span>
						</label>
					{:else}
						<label class="block text-sm">
							<span class="mb-1 block font-medium text-slate-900">{spec.label}</span>
							<textarea
								rows="3"
								maxlength={spec.max_len}
								bind:value={current.maintenance_banner}
								placeholder="Kosongkan bila tidak ada pemeliharaan"
								class="w-full rounded-md border border-slate-300 px-3 py-2 text-sm"
							></textarea>
							<span class="mt-1 block text-xs text-slate-500">{spec.hint}</span>
						</label>
					{/if}
				</div>
			{/each}
		</section>

		{#if session.activeContext?.scope_type === "INSTITUTION" && session.enabledModules.includes("attendance")}
			{#key session.activeContext.id}<AttendanceLocationCard />{/key}
		{/if}

		<section class="rounded-lg border border-slate-200 bg-slate-50 p-4 text-sm">
			<p class="font-semibold text-slate-900">Pengaturan lain ada di halaman masing-masing</p>
			<p class="mt-1 text-xs text-slate-600">
				Setelan di sini hanya yang benar-benar dibaca oleh sistem. Pengaturan lain tidak
				disimpan di halaman ini agar tidak ada setelan yang tampak tersimpan tetapi tidak berlaku.
			</p>
			<ul class="mt-3 grid gap-1.5 text-xs sm:grid-cols-2">
				<li>
					<a class="font-medium text-teal-800 underline-offset-2 hover:underline" href="/onboarding">Identitas lembaga &amp; unit</a>
					<span class="text-slate-500">(Profil &amp; lembaga)</span>
				</li>
				<li>
					<a class="font-medium text-teal-800 underline-offset-2 hover:underline" href="/numbering">Format penomoran dokumen</a>
					<span class="text-slate-500">(Nomor induk)</span>
				</li>
				<li>
					<a class="font-medium text-teal-800 underline-offset-2 hover:underline" href="/print-settings">Kop surat, ukuran kertas, dan huruf cetak</a>
					<span class="text-slate-500">(Kop &amp; cetak)</span>
				</li>
				<li>
					<a class="font-medium text-teal-800 underline-offset-2 hover:underline" href="/mobile">Fitur aplikasi mobile per peran</a>
					<span class="text-slate-500">(Aplikasi mobile)</span>
				</li>
				<li>
					<span class="font-medium text-slate-800">Pembayaran &amp; kanal tagihan</span>
					<span class="text-slate-500">(modul Tagihan)</span>
				</li>
			</ul>
		</section>
	</div>
{:else if tab === "merek"}
	<BrandCard />
{:else if tab === "cadangan"}
	<BackupScheduleCard />
{:else if tab === "domain-email"}
	<EmailDomainsCard />
{:else}
	<div class="space-y-4">
		{#if mfaError}
			<div><Banner tone="danger">{mfaError}</Banner></div>
		{/if}
		{#if mfaNotice}
			<div><Banner tone="success">{mfaNotice}</Banner></div>
		{/if}

		<section class="rounded-lg border border-slate-200 bg-white p-5">
			<h2 class="text-sm font-semibold text-slate-900">Verifikasi dua langkah (MFA) akun saya</h2>
			<p class="mt-1 text-xs text-slate-500">
				Status:
				<strong class="text-slate-800">{mfaEnabled ? "Aktif" : "Belum aktif"}</strong>
				{#if mfaRequired} · diwajibkan oleh kebijakan ruang kerja ini{/if}
				{#if mfaEnabled} · sisa kode pemulihan: {recoveryLeft}{/if}
			</p>

			{#if enroll}
				<div class="mt-4 space-y-3">
					<Banner tone="info" title="Daftarkan aplikasi autentikator">
						Masukkan kunci berikut ke Google Authenticator, Authy, atau aplikasi sejenis, lalu isi kode 6 digit yang muncul.
					</Banner>
					<div class="rounded-lg bg-slate-50 p-3 text-xs text-slate-700">
						<p class="font-medium text-slate-800">Kunci rahasia</p>
						<p class="font-mono break-all">{enroll.secret}</p>
						{#if enroll.recovery_codes.length > 0}
							<p class="mt-2 font-medium text-slate-800">Kode pemulihan (simpan sekarang, hanya tampil sekali)</p>
							<p class="font-mono break-all">{enroll.recovery_codes.join(" · ")}</p>
						{/if}
					</div>
					<form
						class="flex flex-wrap items-end gap-2"
						onsubmit={(e) => {
							e.preventDefault();
							void confirmEnroll();
						}}
					>
						<label class="block text-sm">
							<span class="mb-1 block font-medium text-slate-800">Kode verifikasi</span>
							<input
								type="text"
								inputmode="numeric"
								autocomplete="one-time-code"
								bind:value={verifyCode}
								required
								class="min-h-11 w-40 rounded-md border border-slate-300 px-3 text-sm"
							/>
						</label>
						<Button type="submit" variant="primary" loading={mfaBusy}>Aktifkan MFA</Button>
						<Button
							onclick={() => {
								enroll = null;
								verifyCode = "";
							}}
						>
							Batal
						</Button>
					</form>
				</div>
			{:else if !mfaEnabled}
				<div class="mt-4">
					<Button variant="primary" icon="shield-check" loading={mfaBusy} onclick={() => void startEnroll()}>
						Daftarkan aplikasi autentikator
					</Button>
				</div>
			{:else}
				<form
					class="mt-4 grid gap-3 sm:grid-cols-[1fr_1fr_auto] sm:items-end"
					onsubmit={(e) => {
						e.preventDefault();
						void disableMfa();
					}}
				>
					<label class="block text-sm">
						<span class="mb-1 block font-medium text-slate-800">Kata sandi</span>
						<input
							type="password"
							autocomplete="current-password"
							bind:value={disablePassword}
						 class={controlClass}
						/>
					</label>
					<label class="block text-sm">
						<span class="mb-1 block font-medium text-slate-800">Kode TOTP atau kode pemulihan</span>
						<input
							type="text"
							inputmode="numeric"
							autocomplete="one-time-code"
							bind:value={disableCode}
						 class={controlClass}
						/>
					</label>
					<Button type="submit" loading={mfaBusy}>Nonaktifkan MFA</Button>
				</form>
			{/if}
		</section>

		{#if policy.length > 0}
			<section class="rounded-lg border border-slate-200 bg-white p-5">
				<h2 class="text-sm font-semibold text-slate-900">Kebijakan MFA per peran</h2>
				<p class="mt-1 text-xs text-slate-500">
					Peran yang dicentang wajib mendaftarkan aplikasi autentikator saat masuk pertama kali.
					Perubahan berlaku untuk semua pengguna ruang kerja ini.
				</p>
				<ul class="mt-3 grid gap-1.5 sm:grid-cols-2">
					{#each policy as item (item.role_code)}
						<li>
							<label class="flex min-h-11 items-center justify-between gap-3 rounded-md border border-slate-200 px-3 text-sm">
								<span class="font-mono text-xs text-slate-800">{item.role_code}</span>
								<input
									type="checkbox"
									checked={item.required}
									onchange={(e) => togglePolicy(item.role_code, e.currentTarget.checked)}
									class="size-4 accent-teal-700"
								/>
							</label>
						</li>
					{/each}
				</ul>
			</section>
		{/if}

		{#if session.permissions.includes("MANAGE") || session.isSuperadmin}
			{#key session.activeContext?.id}<SignInProvidersCard />{/key}
		{/if}
	</div>
{/if}
