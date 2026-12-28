<script lang="ts">
// Connecting a Google Workspace, and how accounts are made and reset.
import { session } from "#lib";
import { dateTimeId } from "../../../shared/core/format";
import {
	controlClass,
	fieldLabelClass,
	fieldLabelTextClass,
} from "../../../shared/ui/form/control";
import {
	Banner,
	Button,
	confirmDialog,
	Dialog,
	StatusBadge,
} from "../../../shared/ui/index";
import {
	clientIdOf,
	errorCode,
	errorText,
	gws,
	type Overview,
	readKeyFile,
} from "./api";
import ScreenFrame from "./ScreenFrame.svelte";
import SettingsForm from "./SettingsForm.svelte";

const { code }: { code: string; viewKey: string } = $props();
const api = gws(session.client);
const canWrite = $derived(!session.viewOnly(code));
const foundation = $derived(
	session.activeContext?.scope_type === "FOUNDATION",
);

let frame = $state<ScreenFrame | null>(null);
let notice = $state<string | null>(null);
let error = $state<string | null>(null);
let connecting = $state(false);
let adminEmail = $state("");
let key = $state.raw<{ name: string; text: string; client: string; id: string | null } | null>(null);
let keyProblem = $state<string | null>(null);
let formError = $state<string | null>(null);
let busy = $state<"connect" | "check" | "disconnect" | null>(null);
let copied = $state(false);

async function readKey(input: HTMLInputElement) {
	const file = input.files?.[0];
	key = null;
	keyProblem = null;
	if (!file) return;
	const text = await file.text().catch(() => "");
	const read = readKeyFile(text);
	if ("problem" in read) keyProblem = read.problem;
	else
		key = {
			name: file.name,
			text,
			client: read.client_email,
			id: clientIdOf(text),
		};
}

function openForm(current: string | null | undefined) {
	adminEmail = current ?? "";
	key = null;
	keyProblem = null;
	formError = null;
	connecting = true;
}

async function connect(replace = false) {
	if (!key) {
		keyProblem ??= "Pilih berkas kuncinya dulu.";
		return;
	}
	busy = "connect";
	formError = null;
	notice = null;
	try {
		const res = await api.connect({
			admin_email: adminEmail.trim(),
			private_key_json: key.text,
			...(replace ? { replace } : {}),
		});
		connecting = false;
		key = null;
		notice = `Terhubung ke ${res.domains.join(", ")}.`;
		await frame?.reload();
	} catch (e) {
		if (errorCode(e) === "GWS_OTHER_WORKSPACE" && !replace) {
			busy = null;
			const accepted = await confirmDialog({
				title: "Ganti ke Google Workspace lain?",
				message: errorText(e, ""),
				confirmLabel: "Ganti Workspace",
				tone: "danger",
			});
			if (accepted) await connect(true);
			return;
		}
		formError = errorText(e, "Google Workspace gagal dihubungkan.");
	} finally {
		busy = null;
	}
}

async function check() {
	busy = "check";
	error = null;
	notice = null;
	try {
		await api.check();
		notice = "Koneksi berjalan normal.";
	} catch (e) {
		error = errorText(e, "Koneksi gagal diperiksa.");
	} finally {
		busy = null;
		await frame?.reload();
	}
}

async function disconnect(overview: Overview) {
	const accepted = await confirmDialog({
		title: "Putuskan Google Workspace?",
		message: `Kunci akses dihapus dan ${overview.counts.accounts} akun dilepas dari Edutren${foundation ? ", termasuk izin untuk lembaga" : ""}. Akun di Google tetap ada dan tetap bisa dipakai.`,
		confirmLabel: "Putuskan koneksi",
		tone: "danger",
	});
	if (!accepted) return;
	busy = "disconnect";
	error = null;
	notice = null;
	try {
		await api.disconnect();
		notice = "Google Workspace diputuskan.";
		await frame?.reload();
	} catch (e) {
		error = errorText(e, "Koneksi gagal diputuskan.");
	} finally {
		busy = null;
	}
}

async function copyScopes(scopes: string[]) {
	try {
		await navigator.clipboard.writeText(scopes.join(","));
		copied = true;
	} catch {
		copied = false;
	}
}
</script>

{#snippet outside(href: string, label: string)}
	<a {href} target="_blank" rel="noopener noreferrer" class="font-medium text-teal-800 underline underline-offset-2 hover:text-teal-900">{label}</a>
{/snippet}

<ScreenFrame bind:this={frame} {code} always title="Koneksi dan pengaturan" description="Google Workspace yang dipakai ruang kerja ini, dan aturan untuk akunnya." icon="settings">
	{#snippet children(overview)}
		{@const connection = overview.connection}
		{#if notice}<Banner tone="success" onDismiss={() => (notice = null)}>{notice}</Banner>{/if}
		{#if error}<Banner tone="danger" onDismiss={() => (error = null)}>{error}</Banner>{/if}

		<section class="rounded-lg border border-slate-200 bg-white p-4 sm:p-5" aria-labelledby="gws-connection">
			<div class="flex flex-wrap items-center gap-3">
				<h2 id="gws-connection" class="mr-auto text-base font-semibold text-slate-900">Google Workspace</h2>
				{#if connection}<StatusBadge value={connection.status} tone={connection.status === "ACTIVE" ? "success" : "danger"} label={connection.status === "ACTIVE" ? "Terhubung" : "Bermasalah"} />{/if}
			</div>
			{#if connection?.owner === "FOUNDATION"}
				<p class="mt-2 text-sm text-slate-700">Lembaga ini memakai Google Workspace yayasan. Anda mengelola akun @{connection.domains[0]} di unit {connection.org_unit_path}.</p>
				{#if canWrite}<div class="mt-4"><Button onclick={() => openForm(null)}>Hubungkan milik lembaga sendiri</Button></div>
				<p class="mt-2 text-sm text-slate-600">Setelah itu akun baru dibuat di Workspace lembaga. Akun lama di Workspace yayasan tetap bisa dikelola.</p>{/if}
			{:else if connection}
				<dl class="mt-3 grid gap-x-6 gap-y-3 text-sm sm:grid-cols-2">
					<div><dt class="text-slate-600">Domain</dt><dd class="break-words font-medium text-slate-900">{connection.domains.join(", ")}</dd></div>
					<div><dt class="text-slate-600">Super admin</dt><dd class="break-all font-medium text-slate-900">{connection.admin_email}</dd></div>
					<div class="min-w-0"><dt class="text-slate-600">Service account</dt><dd class="break-all font-medium text-slate-900">{connection.client_email}</dd></div>
					<div><dt class="text-slate-600">Terakhir diperiksa</dt><dd class="font-medium text-slate-900">{dateTimeId(connection.checked_at)}</dd></div>
				</dl>
				{#if canWrite}
					<div class="mt-4 flex flex-wrap gap-2">
						<Button icon="refresh" loading={busy === "check"} onclick={() => void check()}>Periksa koneksi</Button>
						<Button icon="key" onclick={() => openForm(connection.admin_email)}>Ganti kunci</Button>
						<Button variant="danger" loading={busy === "disconnect"} onclick={() => void disconnect(overview)}>Putuskan</Button>
					</div>
				{/if}
			{:else}
				<p class="mt-2 text-sm text-slate-700">{foundation ? "Yayasan belum menghubungkan Google Workspace." : "Lembaga ini belum terhubung. Hubungkan Google Workspace milik lembaga, atau minta yayasan mengizinkan lembaga ini memakai miliknya."}</p>
				{#if canWrite}<div class="mt-4"><Button variant="primary" icon="link" onclick={() => openForm(null)}>Hubungkan Google Workspace</Button></div>{/if}
			{/if}
		</section>

		{#if connection}
			{#key overview}
				<SettingsForm {overview} {canWrite} {foundation} inFoundation={!!session.activeContext?.foundation_id && !foundation} onSaved={() => { notice = "Pengaturan disimpan."; void frame?.reload(); }} />
			{/key}
		{/if}

		<Dialog open={connecting} title="Hubungkan Google Workspace" size="lg" onClose={() => (connecting = false)}>
			<form id="gws-connect" class="space-y-6 text-sm text-slate-700" onsubmit={(e) => { e.preventDefault(); void connect(); }}>
				{#if formError}<Banner tone="danger">{formError}</Banner>{/if}
				<section class="space-y-2">
					<h3 class="font-semibold text-slate-900">1. Buat kunci di Google Cloud</h3>
					<p>Masuk ke {@render outside("https://console.cloud.google.com/apis/library/admin.googleapis.com", "Google Cloud")} dengan akun super admin, lalu aktifkan Admin SDK API. Setelah itu buat {@render outside("https://console.cloud.google.com/iam-admin/serviceaccounts", "service account")}, buka tab Keys, dan unduh kunci baru berformat JSON.</p>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Berkas kunci (.json)</span>
						<input class="{controlClass} py-2" type="file" accept=".json,application/json" aria-invalid={keyProblem ? "true" : undefined} aria-describedby={keyProblem ? "key-problem" : undefined} onchange={(e) => void readKey(e.currentTarget)} />
					</label>
					{#if keyProblem}<p id="key-problem" class="text-rose-700" role="alert">{keyProblem}</p>{/if}
					{#if key}<p class="break-all text-slate-900">Service account: {key.client}</p>{/if}
				</section>
				<section class="space-y-2">
					<h3 class="font-semibold text-slate-900">2. Beri izin di Admin Google</h3>
					<p>Buka {@render outside("https://admin.google.com/ac/owl/domainwidedelegation", "Delegasi seluruh domain")}, pilih Tambahkan baru, lalu isi dua kolomnya.</p>
					<p>Client ID: {#if key?.id}<code class="select-all font-mono text-slate-900">{key.id}</code>{:else}<span class="text-slate-600">tampil setelah berkas kunci dipilih</span>{/if}</p>
					<p>Cakupan OAuth:</p>
					<code class="block select-all break-all rounded-md border border-slate-200 bg-slate-50 p-3 font-mono text-xs text-slate-900">{overview.scopes.join(",")}</code>
					<Button icon={copied ? "check" : "copy"} onclick={() => void copyScopes(overview.scopes)}>{copied ? "Cakupan disalin" : "Salin cakupan"}</Button>
				</section>
				<section class="space-y-2">
					<h3 class="font-semibold text-slate-900">3. Isi email super admin</h3>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Email super admin Google Workspace</span>
						<input class={controlClass} type="email" required autocomplete="off" placeholder="admin@sekolah.sch.id" bind:value={adminEmail} />
					</label>
					<p>Kunci disimpan terenkripsi di server ini dan tidak pernah ditampilkan lagi.{foundation ? "" : " Yayasan juga tidak bisa melihatnya."}</p>
				</section>
			</form>
			{#snippet footer()}
				<Button onclick={() => (connecting = false)}>Batal</Button>
				<Button variant="primary" loading={busy === "connect"} onclick={() => (document.getElementById("gws-connect") as HTMLFormElement | null)?.requestSubmit()}>Hubungkan</Button>
			{/snippet}
		</Dialog>
	{/snippet}
</ScreenFrame>
