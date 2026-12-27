<script lang="ts">
// A person's own Google accounts on their profile: ask for an address, reset the password.
import { onMount } from "svelte";
import { session } from "#lib";
import { dateTimeId, relative } from "../shared/core/format";
import {
	controlClass,
	fieldLabelClass,
	fieldLabelTextClass,
} from "../shared/ui/form/control";
import PasswordInput from "../shared/ui/form/PasswordInput.svelte";
import { Banner, Button, Dialog, StatusBadge } from "../shared/ui/index";
import {
	type AccountRequest,
	errorCode,
	errorText,
	gws,
	OWN_RESET_LABEL,
	type OwnAccount,
	type OwnAccounts,
	type PasswordRow,
	REQUEST_LABEL,
	REQUEST_TONE,
	STATUS_LABEL,
	STATUS_TONE,
} from "../modules/services/google-workspace/api";
import PasswordList from "../modules/services/google-workspace/PasswordList.svelte";

const api = gws(session.client);

let own = $state.raw<OwnAccounts | null>(null);
let error = $state<string | null>(null);
let notice = $state<string | null>(null);

let resetting = $state.raw<OwnAccount | null>(null);
let password = $state("");
let made = $state.raw<PasswordRow | null>(null);
let saving = $state(false);
let formError = $state<string | null>(null);
let needsPassword = $state(false);

let claiming = $state(false);
let local = $state("");

const waitingClaim = $derived(
	own?.requests.some((r) => r.kind === "CLAIM" && r.status === "PENDING") ??
		false,
);
const shownRequests = $derived(
	own?.requests.filter((r) => r.kind === "CLAIM" || r.status !== "DONE") ?? [],
);

async function load() {
	error = null;
	try {
		own = await api.own();
	} catch (e) {
		error = errorText(e, "Akun Google gagal dimuat.");
	}
}

function openReset(account: OwnAccount) {
	resetting = account;
	password = "";
	made = null;
	formError = null;
	needsPassword = false;
	notice = null;
}

async function reset() {
	const account = resetting;
	if (!account) return;
	saving = true;
	formError = null;
	try {
		const res = await api.resetOwn(account.id, password);
		if (res.temporary_password)
			made = {
				full_name: session.userName ?? account.email,
				email: account.email,
				password: res.temporary_password,
			};
		else {
			resetting = null;
			notice = "Permintaan dikirim ke admin. Anda diberi tahu setelah disetujui.";
		}
		await load();
	} catch (e) {
		needsPassword = errorCode(e) === "PASSWORD_NOT_SET";
		formError = errorText(e, "Kata sandi Google gagal diatur ulang.");
	} finally {
		saving = false;
		password = "";
	}
}

async function claim() {
	saving = true;
	formError = null;
	try {
		await api.claim(`${local.trim().toLowerCase()}@${own?.claim?.domain ?? ""}`);
		claiming = false;
		notice = "Pengajuan dikirim ke admin.";
		await load();
	} catch (e) {
		formError = errorText(e, "Pengajuan gagal dikirim.");
	} finally {
		saving = false;
	}
}

async function cancel(request: AccountRequest) {
	notice = null;
	error = null;
	try {
		await api.cancelRequest(request.id);
		notice = "Pengajuan dibatalkan.";
		await load();
	} catch (e) {
		notice = null;
		error = errorText(e, "Pengajuan gagal dibatalkan.");
	}
}

onMount(() => void load());
</script>

{#if own?.listed && (own.connected || own.accounts.length > 0) || error}
	<section class="rounded-lg border border-slate-200 bg-white p-4 sm:p-5" aria-labelledby="my-google">
		<div class="flex flex-wrap items-center gap-3">
			<h2 id="my-google" class="mr-auto text-base font-semibold text-slate-900">Akun Google</h2>
			{#if own?.claim && !waitingClaim}
				<Button icon="plus" onclick={() => { claiming = true; local = own?.claim?.suggestion?.split("@")[0] ?? ""; formError = null; notice = null; }}>{own.accounts.length > 0 ? "Ajukan alamat lain" : "Ajukan alamat email"}</Button>
			{/if}
		</div>
		{#if notice}<div class="mt-3"><Banner tone="success" onDismiss={() => (notice = null)}>{notice}</Banner></div>{/if}
		{#if error}<div class="mt-3"><Banner tone="danger">{error}{#snippet actions()}<Button onclick={() => void load()}>Coba lagi</Button>{/snippet}</Banner></div>{/if}
		{#if own}
			{#if own.accounts.length === 0 && shownRequests.length === 0}
				<p class="mt-2 text-sm text-slate-600">{own.claim ? `Anda belum punya email @${own.claim.domain}. Ajukan alamatnya, lalu admin menyetujui.` : "Anda belum punya email Google dari lembaga. Hubungi admin bila memerlukannya."}</p>
			{/if}
			<ul class="mt-2 divide-y divide-slate-200 text-sm">
				{#each own.accounts as account (account.id)}
					{@const label = OWN_RESET_LABEL[account.reset]}
					<li class="flex flex-wrap items-center gap-x-4 gap-y-2 py-3">
						<div class="min-w-0 flex-1 basis-56">
							<p class="break-all font-medium text-slate-900">{account.email}</p>
							<p class="text-slate-600">
								{#if account.status === "SUSPENDED"}Sedang ditangguhkan. Hubungi admin untuk mengaktifkannya.
								{:else if account.reset === "WAITING"}Permintaan atur ulang kata sandi menunggu admin.
								{:else if !account.password_issued}Siap dipakai. Ambil kata sandi pertamanya.
								{:else if account.password_reset_at}Kata sandi terakhir diatur ulang {dateTimeId(account.password_reset_at)}.
								{:else}Lupa kata sandi Google? Atur ulang dengan kata sandi Edutren Anda.{/if}
							</p>
						</div>
						{#if account.status === "SUSPENDED"}<StatusBadge value={account.status} tone={STATUS_TONE[account.status]} label={STATUS_LABEL[account.status]} />{/if}
						{#if label}<Button variant={account.password_issued ? "secondary" : "primary"} icon="key" label="{label} {account.email}" onclick={() => openReset(account)}>{account.password_issued ? label : "Ambil kata sandi pertama"}</Button>{/if}
					</li>
				{/each}
				{#each shownRequests as request (request.id)}
					<li class="flex flex-wrap items-center gap-x-4 gap-y-2 py-3">
						<div class="min-w-0 flex-1 basis-56">
							<p class="break-words text-slate-900">{request.kind === "CLAIM" ? "Pengajuan alamat" : "Permintaan atur ulang"} <span class="break-all font-medium">{request.email}</span></p>
							<p class="text-slate-600">{relative(request.created_at)}{request.note ? `. Pesan admin: ${request.note}` : ""}</p>
						</div>
						<StatusBadge value={request.status} tone={REQUEST_TONE[request.status]} label={REQUEST_LABEL[request.status]} />
						{#if request.status === "PENDING"}<Button variant="ghost" label="Batalkan pengajuan {request.email}" onclick={() => void cancel(request)}>Batalkan</Button>{/if}
					</li>
				{/each}
			</ul>
		{/if}
	</section>
{/if}

<Dialog open={resetting !== null} title={made ? "Kata sandi sementara" : resetting?.password_issued === false ? "Ambil kata sandi pertama" : "Atur ulang kata sandi Google"} description={resetting?.email} size="sm" onClose={() => (resetting = null)}>
	{#if made}
		<PasswordList rows={[made]} />
	{:else}
		<form id="google-reset" class="space-y-4" onsubmit={(e) => { e.preventDefault(); void reset(); }}>
			{#if formError}<Banner tone="danger">{formError}{#snippet actions()}{#if needsPassword}<Button href="/forgot-password">Buat kata sandi Edutren</Button>{/if}{/snippet}</Banner>{/if}
			<p class="text-sm text-slate-700">{resetting?.reset === "ASK" ? "Masukkan kata sandi Edutren untuk mengirim permintaan ke admin." : "Masukkan kata sandi Edutren untuk memastikan ini Anda. Kata sandi Google yang lama langsung tidak berlaku."}</p>
			<PasswordInput bind:value={password} label="Kata sandi Edutren" autocomplete="current-password" />
			{#if own?.sso_provider}<p class="text-sm text-slate-600">Biasa masuk tanpa kata sandi Edutren? <a class="font-medium text-teal-800 underline underline-offset-2" href="/forgot-password">Buat dulu di sini</a>, atau minta admin mengatur ulangnya.</p>{/if}
		</form>
	{/if}
	{#snippet footer()}
		{#if made}
			<Button onclick={() => (resetting = null)}>Sudah dicatat, tutup</Button>
		{:else}
			<Button onclick={() => (resetting = null)}>Batal</Button>
			<Button variant="primary" loading={saving} disabled={!password} onclick={() => (document.getElementById("google-reset") as HTMLFormElement | null)?.requestSubmit()}>{resetting?.reset === "ASK" ? "Kirim permintaan" : resetting?.password_issued === false ? "Tampilkan kata sandi" : "Atur ulang"}</Button>
		{/if}
	{/snippet}
</Dialog>

<Dialog open={claiming} title="Ajukan alamat email" size="sm" onClose={() => (claiming = false)}>
	<form id="google-claim" class="space-y-4" onsubmit={(e) => { e.preventDefault(); void claim(); }}>
		{#if formError}<Banner tone="danger">{formError}</Banner>{/if}
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Alamat yang diinginkan</span>
			<span class="flex items-center gap-2">
				<input class={controlClass} required maxlength="60" pattern="[A-Za-z0-9._\-]+" title="Huruf, angka, titik, garis bawah, atau tanda hubung" autocapitalize="off" spellcheck="false" bind:value={local} />
				<span class="shrink-0 text-slate-700">@{own?.claim?.domain}</span>
			</span>
		</label>
		<p class="text-sm text-slate-600">Setelah admin menyetujui, kata sandi pertamanya Anda ambil sendiri di halaman ini.</p>
	</form>
	{#snippet footer()}
		<Button onclick={() => (claiming = false)}>Batal</Button>
		<Button variant="primary" loading={saving} onclick={() => (document.getElementById("google-claim") as HTMLFormElement | null)?.requestSubmit()}>Kirim pengajuan</Button>
	{/snippet}
</Dialog>
