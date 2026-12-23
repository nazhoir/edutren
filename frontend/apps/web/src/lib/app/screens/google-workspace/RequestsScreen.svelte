<script lang="ts">
// Addresses people asked for, and resets that need an admin's yes.
import { onMount } from "svelte";
import { session } from "#lib";
import { relative } from "../../../shared/core/format";
import {
	controlClass,
	fieldLabelClass,
	fieldLabelTextClass,
} from "../../../shared/ui/form/control";
import {
	Banner,
	Button,
	Dialog,
	EmptyState,
	StatusBadge,
	Tabs,
} from "../../../shared/ui/index";
import {
	type AccountRequest,
	errorText,
	gws,
	KIND_LABEL,
	REQUEST_LABEL,
	REQUEST_TONE,
	unitName,
} from "./api";
import ScreenFrame from "./ScreenFrame.svelte";

const { code }: { code: string; viewKey: string } = $props();
const api = gws(session.client);
const canWrite = $derived(!session.viewOnly(code));

let tab = $state("open");
let rows = $state.raw<AccountRequest[]>([]);
let loading = $state(true);
let loadError = $state<string | null>(null);
let notice = $state<string | null>(null);

let deciding = $state.raw<{ row: AccountRequest; accept: boolean } | null>(null);
let email = $state("");
let unit = $state("");
let units = $state.raw<string[]>([]);
let note = $state("");
let saving = $state(false);
let error = $state<string | null>(null);

async function load() {
	loading = true;
	loadError = null;
	try {
		rows = await api.requests(tab === "all");
	} catch (e) {
		loadError = errorText(e, "Pengajuan gagal dimuat.");
	} finally {
		loading = false;
	}
}

function decide(row: AccountRequest, accept: boolean) {
	deciding = { row, accept };
	email = row.email;
	unit = "";
	note = "";
	error = null;
	if (accept && row.kind === "CLAIM" && units.length === 0)
		void api
			.orgUnits()
			.then((found) => (units = found.map((u) => u.path).sort()))
			.catch(() => undefined);
}

async function save() {
	if (!deciding) return;
	const { row, accept } = deciding;
	saving = true;
	error = null;
	notice = null;
	try {
		if (accept)
			await api.approve(
				row.id,
				row.kind === "CLAIM"
					? { email: email.trim(), org_unit_path: unit || undefined }
					: {},
			);
		else await api.reject(row.id, note);
		notice = accept
			? row.kind === "CLAIM"
				? `Akun ${email.trim()} siap untuk ${row.full_name}.`
				: `${row.full_name} bisa mengatur ulang kata sandinya dalam 24 jam.`
			: `Pengajuan ${row.full_name} ditolak.`;
		deciding = null;
		await load();
	} catch (e) {
		error = errorText(e, "Keputusan gagal disimpan.");
	} finally {
		saving = false;
	}
}

const what = (row: AccountRequest) =>
	row.kind === "CLAIM" ? "Minta alamat" : "Minta atur ulang kata sandi";

onMount(() => void load());
</script>

<ScreenFrame {code} title="Pengajuan akun Google" description="Permintaan alamat email baru dan atur ulang kata sandi." icon="inbox">
	{#snippet children()}
		<Tabs label="Pengajuan yang ditampilkan" active={tab} onChange={(key) => { tab = key; void load(); }} tabs={[{ key: "open", label: "Perlu diputuskan" }, { key: "all", label: "Semua" }]} />
		{#if notice}<Banner tone="success" onDismiss={() => (notice = null)}>{notice}</Banner>{/if}
		{#if loadError}
			<Banner tone="danger" title="Pengajuan gagal dimuat">
				{loadError}
				{#snippet actions()}<Button onclick={() => void load()}>Coba lagi</Button>{/snippet}
			</Banner>
		{:else if loading && rows.length === 0}
			<p class="py-10 text-center text-sm text-slate-600" role="status">Memuat pengajuan…</p>
		{:else if rows.length === 0}
			<EmptyState icon="check-circle" title={tab === "open" ? "Tidak ada yang menunggu" : "Belum pernah ada pengajuan"} description="Siswa dan pegawai mengajukan alamat email dari halaman Profil mereka." />
		{:else}
			<ul class="divide-y divide-slate-200 rounded-lg border border-slate-200 bg-white" aria-busy={loading}>
				{#each rows as row (row.id)}
					<li class="flex flex-wrap items-center gap-x-4 gap-y-3 px-4 py-3 text-sm">
						<div class="min-w-0 flex-1 basis-64">
							<p class="font-medium text-slate-900">{row.full_name} <span class="font-normal text-slate-600">({KIND_LABEL[row.person_kind].toLowerCase()})</span></p>
							<p class="break-words text-slate-700">{what(row)} <span class="break-all">{row.email}</span></p>
							<p class="text-slate-600">{relative(row.created_at)}{row.note ? `. Catatan: ${row.note}` : ""}</p>
						</div>
						{#if row.status !== "PENDING"}
							<StatusBadge value={row.status} tone={REQUEST_TONE[row.status]} label={REQUEST_LABEL[row.status]} />
						{:else if canWrite}
							<div class="flex gap-2">
								<Button label="Tolak pengajuan {row.full_name}" onclick={() => decide(row, false)}>Tolak</Button>
								<Button variant="primary" label="Setujui pengajuan {row.full_name}" onclick={() => decide(row, true)}>Setujui</Button>
							</div>
						{/if}
					</li>
				{/each}
			</ul>
		{/if}
	{/snippet}
</ScreenFrame>

{#if deciding}
	{@const { row, accept } = deciding}
	<Dialog open title={accept ? (row.kind === "CLAIM" ? "Buat akun ini di Google?" : "Izinkan atur ulang kata sandi?") : "Tolak pengajuan?"} description="{row.full_name}, {KIND_LABEL[row.person_kind].toLowerCase()}" size="sm" onClose={() => (deciding = null)}>
		<form id="decide-request" class="space-y-4 text-sm" onsubmit={(e) => { e.preventDefault(); void save(); }}>
			{#if error}<Banner tone="danger">{error}</Banner>{/if}
			{#if !accept}
				<label class={fieldLabelClass}>
					<span class={fieldLabelTextClass}>Alasan (boleh kosong)</span>
					<textarea class="{controlClass} py-2" rows="3" maxlength="300" bind:value={note}></textarea>
				</label>
				<p class="text-slate-600">Alasannya ikut dikirim ke pemohon.</p>
			{:else if row.kind === "CLAIM"}
				<label class={fieldLabelClass}>
					<span class={fieldLabelTextClass}>Alamat email</span>
					<input class={controlClass} type="email" required bind:value={email} />
				</label>
				<label class={fieldLabelClass}>
					<span class={fieldLabelTextClass}>Unit organisasi</span>
					<select class={controlClass} bind:value={unit}>
						<option value="">Sesuai pengaturan</option>
						{#each units as path (path)}<option value={path}>{unitName(path)}</option>{/each}
					</select>
				</label>
				<p class="text-slate-600">Pemohon mengambil kata sandi pertamanya sendiri di Profil, bagian Akun Google.</p>
			{:else}
				<p class="text-slate-700">Pemohon mengatur ulang kata sandi {row.email} sendiri dengan memasukkan kata sandi Edutren. Izinnya berlaku 24 jam untuk satu kali.</p>
			{/if}
		</form>
		{#snippet footer()}
			<Button onclick={() => (deciding = null)}>Batal</Button>
			<Button variant={accept ? "primary" : "danger"} loading={saving} onclick={() => (document.getElementById("decide-request") as HTMLFormElement | null)?.requestSubmit()}>{accept ? (row.kind === "CLAIM" ? "Buat akun" : "Izinkan") : "Tolak pengajuan"}</Button>
		{/snippet}
	</Dialog>
{/if}
