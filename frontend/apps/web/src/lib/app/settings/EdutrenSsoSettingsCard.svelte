<script lang="ts">
// Instance-level Edutren SSO configuration (superadmin only).
// Stores issuer override, client_id, and encrypted client_secret in
// `core_platform_config` (`GET/PUT /api/v1/system/sso`), with env fallback.
import { onMount } from "svelte";
import { session } from "#lib";
import { controlMonoClass } from "../../shared/ui/form/control";
import {
	Banner,
	Button,
	confirmDialog,
	Icon,
	StatusBadge,
} from "../../shared/ui/index";

interface EdutrenSsoCfg {
	issuer: string;
	issuer_override: string;
	default_issuer: string;
	client_id: string;
	has_client_secret: boolean;
	source: "database" | "env" | "none";
	callback_url: string;
	configured: boolean;
}

let cfg = $state<EdutrenSsoCfg>({
	issuer: "https://api.edutren.com",
	issuer_override: "",
	default_issuer: "https://api.edutren.com",
	client_id: "",
	has_client_secret: false,
	source: "none",
	callback_url: "",
	configured: false,
});
let issuerInput = $state("");
let clientIdInput = $state("");
let clientSecretInput = $state("");
let loading = $state(true);
let busy = $state(false);
let copied = $state(false);
let notice = $state<string | null>(null);
let error = $state<string | null>(null);

const sourceLabel = $derived(
	cfg.source === "database"
		? "Pengaturan aplikasi"
		: cfg.source === "env"
			? "Environment server"
			: "Belum diatur",
);

function applyConfig(data: EdutrenSsoCfg) {
	cfg = data;
	issuerInput = data.issuer_override;
	clientIdInput = data.client_id;
	clientSecretInput = "";
}

async function load() {
	loading = true;
	error = null;
	try {
		const res = await session.client.apiList<{ data?: EdutrenSsoCfg }>("/system/sso");
		if (res?.data) applyConfig(res.data);
	} catch (err) {
		error =
			err instanceof Error ? err.message : "Gagal memuat pengaturan SSO Edutren.";
	} finally {
		loading = false;
	}
}

async function save(event: SubmitEvent) {
	event.preventDefault();
	busy = true;
	error = null;
	notice = null;
	try {
		const res = await session.client.apiWrite<EdutrenSsoCfg>("/system/sso", {
			method: "PUT",
			body: JSON.stringify({
				issuer: issuerInput.trim(),
				client_id: clientIdInput.trim(),
				client_secret: clientSecretInput.trim() || undefined,
			}),
		});
		if (res.data) applyConfig(res.data);
		notice = "Pengaturan SSO Edutren tersimpan dan langsung aktif tanpa restart layanan.";
	} catch (err) {
		error =
			err instanceof Error ? err.message : "Gagal menyimpan pengaturan SSO Edutren.";
	} finally {
		busy = false;
	}
}

async function clearConfig() {
	if (
		!(await confirmDialog({
			title: "Hapus pengaturan SSO?",
			message:
				"Masuk lewat akun Edutren kembali mengikuti pengaturan bawaan server, bila ada.",
		}))
	) {
		return;
	}
	busy = true;
	error = null;
	notice = null;
	try {
		const res = await session.client.apiWrite<EdutrenSsoCfg>("/system/sso", {
			method: "PUT",
			body: JSON.stringify({ clear: true }),
		});
		if (res.data) applyConfig(res.data);
		notice = "Pengaturan SSO aplikasi dihapus.";
	} catch (err) {
		error =
			err instanceof Error ? err.message : "Gagal menghapus pengaturan SSO Edutren.";
	} finally {
		busy = false;
	}
}

async function copyCallback() {
	if (!cfg.callback_url) return;
	try {
		await navigator.clipboard.writeText(cfg.callback_url);
		copied = true;
		setTimeout(() => (copied = false), 2000);
	} catch {
		error = "Gagal menyalin otomatis. Pilih dan salin alamat callback secara manual.";
	}
}

onMount(() => void load());
</script>

<section class="space-y-4 rounded-xl border border-slate-200 bg-white p-5" aria-labelledby="sso-settings-title">
	<div class="flex flex-wrap items-start justify-between gap-2">
		<div>
			<h2 id="sso-settings-title" class="text-base font-semibold text-slate-900">
				Pengaturan SSO Edutren
			</h2>
			<p class="mt-1 text-sm text-slate-600">
				Hubungkan login SSO akun Edutren dari halaman detail token di dashboard Edutren.
			</p>
		</div>
		<StatusBadge
			value={cfg.configured ? "ACTIVE" : "DRAFT"}
			tone={cfg.configured ? "success" : "warning"}
			label={cfg.configured ? "Terkonfigurasi" : "Belum diatur"}
		/>
	</div>

	{#if notice}<Banner tone="success" onDismiss={() => (notice = null)}>{notice}</Banner>{/if}
	{#if error}<Banner tone="danger" onDismiss={() => (error = null)}>{error}</Banner>{/if}

	{#if loading}
		<p class="py-4 text-sm text-slate-600">Memuat pengaturan SSO Edutren…</p>
	{:else}
		<div class="rounded-lg border border-slate-200 bg-slate-50/70 p-3 sm:p-4">
			<div class="flex flex-wrap items-center justify-between gap-2">
				<p class="text-xs font-semibold text-slate-700">Alamat callback</p>
				<span class="text-xs text-slate-600">Sumber aktif: {sourceLabel}</span>
			</div>
			<div class="mt-2 flex flex-col gap-2 sm:flex-row sm:items-center">
				<code class="min-w-0 flex-1 break-all rounded-md border border-slate-300 bg-white px-3 py-2.5 font-mono text-xs text-slate-800">
					{cfg.callback_url || "-"}
				</code>
				<Button size="sm" variant="secondary" icon={copied ? "check" : "copy"} onclick={() => void copyCallback()} class="min-h-11 shrink-0">
					{copied ? "Tersalin" : "Salin"}
				</Button>
			</div>
			<p class="mt-2 text-xs text-slate-600">
				Salin alamat ini ke kolom <strong>Alamat callback</strong> pada halaman detail token di dashboard Edutren.
			</p>
		</div>

		<form onsubmit={save} class="grid gap-4 sm:grid-cols-2">
			<div class="sm:col-span-2">
				<label for="edutren-sso-issuer" class="mb-1 block text-sm font-medium text-slate-800">
					Alamat SSO
				</label>
				<input
					id="edutren-sso-issuer"
					type="url"
					class={controlMonoClass}
					placeholder={cfg.default_issuer}
					bind:value={issuerInput}
					aria-describedby="edutren-sso-issuer-hint"
				/>
				<p id="edutren-sso-issuer-hint" class="mt-1 text-xs text-slate-600">
					Opsional. Kosongkan untuk mengikuti alamat layanan lisensi secara otomatis ({cfg.default_issuer}).
				</p>
			</div>

			<div>
				<label for="edutren-sso-client-id" class="mb-1 block text-sm font-medium text-slate-800">
					Client ID <span class="text-rose-600" aria-hidden="true">*</span>
					<span class="sr-only">(wajib)</span>
				</label>
				<input
					id="edutren-sso-client-id"
					type="text"
					required
					autocomplete="off"
					class={controlMonoClass}
					placeholder="Tempel Client ID dari detail token"
					bind:value={clientIdInput}
				/>
			</div>

			<div>
				<label for="edutren-sso-client-secret" class="mb-1 block text-sm font-medium text-slate-800">
					Client secret
					{#if !cfg.has_client_secret}
						<span class="text-rose-600" aria-hidden="true">*</span>
						<span class="sr-only">(wajib)</span>
					{/if}
				</label>
				<input
					id="edutren-sso-client-secret"
					type="password"
					autocomplete="new-password"
					required={!cfg.has_client_secret}
					class={controlMonoClass}
					placeholder={cfg.has_client_secret ? "Sudah tersimpan (kosongkan jika tidak diganti)" : "Tempel client secret"}
					bind:value={clientSecretInput}
					aria-describedby="edutren-sso-secret-hint"
				/>
				<p id="edutren-sso-secret-hint" class="mt-1 text-xs text-slate-600">
					Disimpan terenkripsi di database dan tidak ditampilkan kembali.
				</p>
			</div>

			<div class="flex flex-wrap items-center gap-2 sm:col-span-2">
				<Button type="submit" variant="primary" loading={busy}>
					Simpan pengaturan SSO
				</Button>
				{#if cfg.source === "database"}
					<Button type="button" variant="danger" disabled={busy} onclick={() => void clearConfig()}>
						<Icon name="trash" size={15} /> Hapus override aplikasi
					</Button>
				{/if}
			</div>
		</form>
	{/if}
</section>
