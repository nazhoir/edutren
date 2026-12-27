<script lang="ts">
// Instance-level Object Storage & Layanan Email configuration (superadmin).
import { onMount } from "svelte";
import { session } from "#lib";
import { fileSize } from "../../shared/core/format";
import { Banner, Button, Progress } from "../../shared/ui/index";
import { controlClass, controlMonoClass } from "../../shared/ui/form/control";

interface StorageCfg {
	mode: "local" | "s3" | "edutren_bridge";
	endpoint: string;
	region: string;
	bucket: string;
	access_key: string;
	url_style: "path" | "virtual";
	prefix: string;
	has_secret_key: boolean;
}

interface StorageUsage {
	backend?: string;
	bucket_name?: string;
	bucket_status?: string;
	used_bytes?: number;
	quota_bytes?: number | null;
	remaining_bytes?: number | null;
	file_count?: number;
}

interface EmailCfg {
	mode: "edutren_bridge" | "smtp";
	from_name: string;
	reply_to: string;
	smtp_env_configured?: boolean;
	smtp_from?: string;
}

interface EmailUsage {
	provider?: string;
	used_today?: number;
	limit_today?: number;
	used_month?: number;
	limit_month?: number;
	default_from?: string;
}

let storage = $state<StorageCfg>({
	mode: "local",
	endpoint: "",
	region: "auto",
	bucket: "",
	access_key: "",
	url_style: "path",
	prefix: "edutren",
	has_secret_key: false,
});
let secretKey = $state("");
let storageUsage = $state<StorageUsage | null>(null);
let email = $state<EmailCfg>({ mode: "edutren_bridge", from_name: "", reply_to: "" });
let emailUsage = $state<EmailUsage | null>(null);
let testTo = $state("");
let ssoSendInvite = $state(false);
let ssoSyncResult = $state<{
	total_users: number;
	synced: number;
	invited: number;
	skipped: string[];
	invite_errors: string[];
} | null>(null);
let busy = $state(false);
let loading = $state(true);
let notice = $state<string | null>(null);
let error = $state<string | null>(null);

async function load() {
	loading = true;
	let loadedOk = false;
	try {
		const [sRes, eRes] = await Promise.all([
			session.client.apiList<{ data?: StorageCfg }>("/system/storage"),
			session.client.apiList<{ data?: EmailCfg }>("/system/email"),
		]);
		if (sRes?.data) storage = { ...storage, ...sRes.data };
		if (eRes?.data) email = { ...email, ...eRes.data };
		loadedOk = true;
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal memuat konfigurasi penyimpanan & email.";
	} finally {
		loading = false;
	}
	if (loadedOk) void loadUsage();
}

async function loadUsage() {
	const [su, eu] = await Promise.allSettled([
		session.client.apiList<{ data?: StorageUsage }>("/system/storage/usage"),
		session.client.apiList<{ data?: EmailUsage }>("/system/email/usage"),
	]);
	storageUsage = su.status === "fulfilled" ? (su.value?.data ?? null) : null;
	emailUsage = eu.status === "fulfilled" ? (eu.value?.data ?? null) : null;
}

async function saveStorage(e: SubmitEvent) {
	e.preventDefault();
	busy = true;
	error = null;
	notice = null;
	try {
		const res = await session.client.apiWrite<StorageCfg>("/system/storage", {
			method: "PUT",
			body: JSON.stringify({
				mode: storage.mode,
				endpoint: storage.endpoint,
				region: storage.region,
				bucket: storage.bucket,
				access_key: storage.access_key,
				secret_key: secretKey.trim() || undefined,
				url_style: storage.url_style,
				prefix: storage.prefix,
			}),
		});
		storage = { ...storage, ...res.data };
		secretKey = "";
		notice = "Konfigurasi penyimpanan disimpan.";
		await loadUsage();
	} catch (err) {
		error = err instanceof Error ? err.message : "Gagal menyimpan penyimpanan.";
	} finally {
		busy = false;
	}
}

async function testStorage() {
	busy = true;
	error = null;
	notice = null;
	try {
		const res = await session.client.apiWrite<{ message?: string }>("/system/storage/test", {
			method: "POST",
		});
		notice = res.data?.message ?? "Uji penyimpanan berhasil.";
	} catch (err) {
		error = err instanceof Error ? err.message : "Uji penyimpanan gagal.";
	} finally {
		busy = false;
	}
}

async function saveEmail(e: SubmitEvent) {
	e.preventDefault();
	busy = true;
	error = null;
	notice = null;
	try {
		const res = await session.client.apiWrite<EmailCfg>("/system/email", {
			method: "PUT",
			body: JSON.stringify({
				mode: email.mode,
				from_name: email.from_name,
				reply_to: email.reply_to,
			}),
		});
		email = { ...email, ...res.data };
		notice = "Konfigurasi email disimpan.";
		await loadUsage();
	} catch (err) {
		error = err instanceof Error ? err.message : "Gagal menyimpan konfigurasi email.";
	} finally {
		busy = false;
	}
}

async function sendTestEmail() {
	if (!testTo.trim()) return;
	busy = true;
	error = null;
	notice = null;
	try {
		const res = await session.client.apiWrite<{ provider?: string; used_today?: number; limit_today?: number }>(
			"/system/email/test",
			{
				method: "POST",
				body: JSON.stringify({ to: testTo.trim() }),
			},
		);
		const limitToday = res.data?.limit_today;
		const quotaText =
			limitToday === 0
				? `${res.data?.used_today ?? "?"} terkirim hari ini (tanpa batas harian)`
				: `${res.data?.used_today ?? "?"}/${limitToday ?? 100} hari ini`;
		notice = `Email uji diproses melalui ${res.data?.provider ?? "Layanan Email Edutren"} (${quotaText}).`;
		await loadUsage();
	} catch (err) {
		error = err instanceof Error ? err.message : "Gagal mengirim email uji.";
	} finally {
		busy = false;
	}
}

async function syncSsoMembers() {
	busy = true;
	error = null;
	notice = null;
	ssoSyncResult = null;
	try {
		const res = await session.client.apiWrite<{
			total_users: number;
			synced: number;
			invited: number;
			skipped: string[];
			invite_errors: string[];
		}>("/sso/sync-edutren", {
			method: "POST",
			body: JSON.stringify({ send_invite: ssoSendInvite }),
		});
		ssoSyncResult = res.data ?? null;
		if (res.data) {
			notice = `Sinkronisasi SSO selesai: ${res.data.synced}/${res.data.total_users} akun disinkronkan${res.data.invited > 0 ? `, ${res.data.invited} undangan email dikirim` : ""}.`;
		}
		await loadUsage();
	} catch (err) {
		error = err instanceof Error ? err.message : "Gagal menyinkronkan anggota SSO.";
	} finally {
		busy = false;
	}
}

onMount(() => void load());
</script>

<div class="space-y-6">
	{#if notice}<Banner tone="success" onDismiss={() => (notice = null)}>{notice}</Banner>{/if}
	{#if error}<Banner tone="danger" onDismiss={() => (error = null)}>{error}</Banner>{/if}

	<section class="space-y-4 rounded-xl border border-slate-200 bg-white p-5">
		<div>
			<h2 class="text-sm font-semibold text-slate-900">Object Storage</h2>
			<p class="mt-1 text-xs text-slate-600">
				Pilih penyimpanan lokal, hubungkan bucket S3-compatible mandiri, atau gunakan Object Storage bawaan Edutren (gratis default 1 GB).
			</p>
		</div>

		<form class="space-y-3" onsubmit={saveStorage}>
			<label class="block text-xs">
				<span class="mb-1 block font-medium text-slate-700">Mode penyimpanan</span>
				<select class="{controlClass} max-w-md" bind:value={storage.mode}>
					<option value="local">Lokal server</option>
					<option value="edutren_bridge">Object Storage Edutren (gratis 1 GB)</option>
					<option value="s3">S3-Compatible mandiri</option>
				</select>
			</label>

			{#if storage.mode === "s3"}
				<div class="grid gap-3 sm:grid-cols-2">
					<label class="text-xs">
						<span class="mb-1 block font-medium text-slate-700">Endpoint S3</span>
						<input class={controlMonoClass} required placeholder="https://<account>.r2.cloudflarestorage.com" bind:value={storage.endpoint} />
					</label>
					<label class="text-xs">
						<span class="mb-1 block font-medium text-slate-700">Bucket</span>
						<input class={controlMonoClass} required placeholder="nama-bucket" bind:value={storage.bucket} />
					</label>
					<label class="text-xs">
						<span class="mb-1 block font-medium text-slate-700">Region</span>
						<input class={controlMonoClass} placeholder="auto" bind:value={storage.region} />
					</label>
					<label class="text-xs">
						<span class="mb-1 block font-medium text-slate-700">Gaya URL</span>
						<select class={controlClass} bind:value={storage.url_style}>
							<option value="path">Path-style (MinIO / kompatibel)</option>
							<option value="virtual">Virtual-hosted</option>
						</select>
					</label>
					<label class="text-xs">
						<span class="mb-1 block font-medium text-slate-700">Access Key ID</span>
						<input class={controlMonoClass} required bind:value={storage.access_key} />
					</label>
					<label class="text-xs">
						<span class="mb-1 block font-medium text-slate-700">
							Secret Access Key {storage.has_secret_key ? "(kosongkan bila tidak diganti)" : ""}
						</span>
						<input class={controlMonoClass} type="password" required={!storage.has_secret_key} bind:value={secretKey} />
					</label>
					<label class="text-xs sm:col-span-2">
						<span class="mb-1 block font-medium text-slate-700">Prefix folder</span>
						<input class={controlMonoClass} placeholder="edutren" bind:value={storage.prefix} />
					</label>
				</div>
			{/if}

			{#if storageUsage && storageUsage.used_bytes !== undefined}
				<div class="rounded-lg bg-slate-50 p-3 text-xs">
					<p class="font-medium text-slate-800">
						Pemakaian: {fileSize(storageUsage.used_bytes)}
						{#if storageUsage.quota_bytes} / {fileSize(storageUsage.quota_bytes)}{/if}
						({storageUsage.file_count ?? 0} berkas)
					</p>
					{#if storageUsage.bucket_name}
						<p class="mt-0.5 text-slate-600">
							Bucket khusus: <span class="font-mono">{storageUsage.bucket_name}</span>
							{#if storageUsage.bucket_status} ({storageUsage.bucket_status}){/if}
						</p>
					{/if}
					{#if storageUsage.quota_bytes}
						<div class="mt-2">
							<Progress value={storageUsage.used_bytes} max={storageUsage.quota_bytes} showValue />
						</div>
					{/if}
				</div>
			{/if}

			<div class="flex flex-wrap gap-2">
				<Button type="submit" variant="primary" disabled={loading} loading={busy}>Simpan penyimpanan</Button>
				<Button type="button" variant="secondary" disabled={loading} loading={busy} onclick={() => void testStorage()}>Uji koneksi</Button>
			</div>
		</form>
	</section>

	<section class="space-y-4 rounded-xl border border-slate-200 bg-white p-5">
		<div>
			<h2 class="text-sm font-semibold text-slate-900">Layanan Email</h2>
			<p class="mt-1 text-xs text-slate-600">
				Secara bawaan email dikirim melalui Layanan Email Edutren dengan kuota bawaan 100 email/hari dan 500 email/bulan (atau 3.000/bulan tanpa batas harian pada Paket Berbayar). Domain pengirim kustom yayasan dan lembaga dapat diatur di menu Pengaturan.
			</p>
		</div>

		<form class="space-y-3" onsubmit={saveEmail}>
			<div class="grid gap-3 sm:grid-cols-3">
				<label class="text-xs">
					<span class="mb-1 block font-medium text-slate-700">Mode pengiriman</span>
					<select class={controlClass} bind:value={email.mode}>
						<option value="edutren_bridge">Layanan Email Edutren (bawaan)</option>
						<option value="smtp">SMTP mandiri (env SMTP_HOST)</option>
					</select>
				</label>
				<label class="text-xs">
					<span class="mb-1 block font-medium text-slate-700">Nama pengirim bawaan</span>
					<input class={controlClass} placeholder="Contoh: Edutren Al-Amin" bind:value={email.from_name} />
				</label>
				<label class="text-xs">
					<span class="mb-1 block font-medium text-slate-700">Reply-To (opsional)</span>
					<input class={controlClass} type="email" placeholder="admin@lembaga.sch.id" bind:value={email.reply_to} />
				</label>
			</div>

			{#if emailUsage && emailUsage.limit_today !== undefined}
				<div class="grid gap-3 rounded-lg bg-slate-50 p-3 text-xs sm:grid-cols-2">
					{#if emailUsage.limit_today > 0}
						<Progress
							label={`Kuota harian (${emailUsage.used_today ?? 0}/${emailUsage.limit_today}, sisa ${Math.max(0, emailUsage.limit_today - (emailUsage.used_today ?? 0))})`}
							value={emailUsage.used_today ?? 0}
							max={Math.max(1, emailUsage.limit_today)}
							showValue
						/>
					{:else}
						<div class="flex flex-col justify-center">
							<span class="font-medium text-slate-800">Kuota harian: tanpa batas harian</span>
							<span class="text-slate-600">Terkirim hari ini: {emailUsage.used_today ?? 0} email</span>
						</div>
					{/if}
					<Progress
						label={`Kuota bulanan (${emailUsage.used_month ?? 0}/${emailUsage.limit_month ?? 500}, sisa ${Math.max(0, (emailUsage.limit_month ?? 500) - (emailUsage.used_month ?? 0))})`}
						value={emailUsage.used_month ?? 0}
						max={Math.max(1, emailUsage.limit_month ?? 500)}
						showValue
					/>
				</div>
			{/if}

			<Button type="submit" variant="primary" loading={busy}>Simpan layanan email</Button>
		</form>

		<form
			class="flex flex-wrap items-end gap-2 border-t border-slate-100 pt-4"
			onsubmit={(e) => {
				e.preventDefault();
				void sendTestEmail();
			}}
		>
			<label class="min-w-52 flex-1 text-xs sm:max-w-sm">
				<span class="mb-1 block font-medium text-slate-700">Kirim email uji ke</span>
				<input class={controlClass} type="email" required placeholder="nama@lembaga.sch.id" bind:value={testTo} />
			</label>
			<Button type="submit" loading={busy}>Kirim email uji</Button>
		</form>
	</section>

	<section class="space-y-4 rounded-xl border border-slate-200 bg-white p-5">
		<div>
			<h2 class="text-sm font-semibold text-slate-900">Sinkronisasi Anggota SSO Edutren</h2>
			<p class="mt-1 text-xs text-slate-600">
				SSO Edutren gratis tanpa batas untuk seluruh paket dan dipakai untuk login aplikasi web serta aplikasi mobile standar. Bila opsi undangan diaktifkan, email aktivasi untuk akun yang belum terverifikasi akan memotong kuota Layanan Email lembaga.
			</p>
		</div>

		<label class="flex items-start gap-2.5 text-xs text-slate-700">
			<input type="checkbox" class="mt-0.5" bind:checked={ssoSendInvite} />
			<span>Kirim email undangan aktivasi untuk anggota yang belum terverifikasi (memakai kuota Layanan Email lembaga)</span>
		</label>

		{#if ssoSyncResult}
			<div class="rounded-lg bg-slate-50 p-3 text-xs text-slate-700">
				<p class="font-medium text-slate-900">
					Total pengguna beremail: {ssoSyncResult.total_users} | Disinkronkan: {ssoSyncResult.synced} | Undangan terkirim: {ssoSyncResult.invited}
				</p>
				{#if ssoSyncResult.skipped.length > 0}
					<p class="mt-1 text-slate-600">Dilewati: {ssoSyncResult.skipped.slice(0, 5).join("; ")}</p>
				{/if}
				{#if ssoSyncResult.invite_errors.length > 0}
					<p class="mt-1 text-red-700">Gagal kirim undangan: {ssoSyncResult.invite_errors.slice(0, 3).join("; ")}</p>
				{/if}
			</div>
		{/if}

		<div>
			<Button type="button" size="sm" variant="secondary" disabled={loading} loading={busy} onclick={() => void syncSsoMembers()}>
				Sinkronkan ke SSO Edutren
			</Button>
		</div>
	</section>
</div>
