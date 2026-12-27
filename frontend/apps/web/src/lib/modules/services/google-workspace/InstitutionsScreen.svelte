<script lang="ts">
// Foundation only: how many accounts each institution has, and who may use the foundation's
// Google Workspace. Names appear only for institutions that allow it.
import { onMount } from "svelte";
import { session } from "#lib";
import { num } from "../../../shared/core/format";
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
	EmptyState,
	StatusBadge,
} from "../../../shared/ui/index";
import {
	type Account,
	errorText,
	gws,
	type InstitutionRow,
	KIND_LABEL,
	STATUS_LABEL,
	STATUS_TONE,
} from "./api";
import ScreenFrame from "./ScreenFrame.svelte";

const { code }: { code: string; viewKey: string } = $props();
const api = gws(session.client);
const canWrite = $derived(!session.viewOnly(code));

let rows = $state.raw<InstitutionRow[]>([]);
let loading = $state(true);
let loadError = $state<string | null>(null);
let notice = $state<string | null>(null);

let sharing = $state.raw<InstitutionRow | null>(null);
let domain = $state("");
let unit = $state("");
let units = $state.raw<string[]>([]);
let saving = $state(false);
let error = $state<string | null>(null);

let viewing = $state.raw<InstitutionRow | null>(null);
let accounts = $state.raw<Account[] | null>(null);
let accountsError = $state<string | null>(null);

async function load() {
	loading = true;
	loadError = null;
	try {
		rows = await api.institutions();
	} catch (e) {
		loadError = errorText(e, "Ringkasan lembaga gagal dimuat.");
	} finally {
		loading = false;
	}
}

function openShare(row: InstitutionRow, domains: string[]) {
	sharing = row;
	domain = row.shared_domain ?? domains[0] ?? "";
	unit = row.shared_org_unit_path ?? `/${row.name.replaceAll("/", " ")}`;
	error = null;
	void api
		.orgUnits()
		.then((found) => (units = found.map((u) => u.path).sort()))
		.catch(() => undefined);
}

async function share() {
	if (!sharing) return;
	saving = true;
	error = null;
	notice = null;
	try {
		await api.share(sharing.institution_id, domain, unit.trim());
		notice = `${sharing.name} kini bisa memakai Google Workspace yayasan di unit ${unit.trim()}.`;
		sharing = null;
		await load();
	} catch (e) {
		error = errorText(e, "Izin gagal disimpan.");
	} finally {
		saving = false;
	}
}

async function stop() {
	const row = sharing;
	if (!row) return;
	const accepted = await confirmDialog({
		title: `Hentikan izin ${row.name}?`,
		message:
			"Admin lembaga tidak bisa lagi mengelola akun di Google Workspace yayasan. Akunnya tetap ada dan tetap bisa dipakai.",
		confirmLabel: "Hentikan izin",
		tone: "danger",
	});
	if (!accepted) return;
	saving = true;
	error = null;
	try {
		await api.stopSharing(row.institution_id);
		notice = `Izin ${row.name} dihentikan.`;
		sharing = null;
		await load();
	} catch (e) {
		error = errorText(e, "Izin gagal dihentikan.");
	} finally {
		saving = false;
	}
}

async function view(row: InstitutionRow) {
	viewing = row;
	accounts = null;
	accountsError = null;
	try {
		accounts = await api.institutionAccounts(row.institution_id);
	} catch (e) {
		accountsError = errorText(e, "Daftar akun gagal dimuat.");
	}
}

const uses = (row: InstitutionRow) =>
	row.has_own_workspace
		? "Memakai Google Workspace sendiri"
		: row.shared_domain
			? `Memakai milik yayasan: @${row.shared_domain}, unit ${row.shared_org_unit_path}`
			: "Belum memakai Google Workspace";

onMount(() => void load());
</script>

<ScreenFrame {code} always title="Google Workspace lembaga" description="Ringkasan akun tiap lembaga dan izin memakai Google Workspace yayasan." icon="building">
	{#snippet children(overview)}
		{@const domains = overview.connection?.domains ?? []}
		{#if notice}<Banner tone="success" onDismiss={() => (notice = null)}>{notice}</Banner>{/if}
		{#if loadError}
			<Banner tone="danger" title="Ringkasan gagal dimuat">
				{loadError}
				{#snippet actions()}<Button onclick={() => void load()}>Coba lagi</Button>{/snippet}
			</Banner>
		{:else if loading && rows.length === 0}
			<p class="py-10 text-center text-sm text-slate-600" role="status">Memuat ringkasan lembaga…</p>
		{:else if rows.length === 0}
			<EmptyState icon="building" title="Belum ada lembaga" description="Lembaga yang terdaftar di yayasan ini tampil di sini." />
		{:else}
			{#if domains.length === 0}<Banner tone="info">Hubungkan Google Workspace yayasan dulu bila ingin mengizinkan lembaga memakainya.</Banner>{/if}
			<ul class="divide-y divide-slate-200 rounded-lg border border-slate-200 bg-white">
				{#each rows as row (row.institution_id)}
					<li class="flex flex-wrap items-center gap-x-4 gap-y-3 px-4 py-3 text-sm">
						<div class="min-w-0 flex-1 basis-64">
							<h2 class="font-medium text-slate-900">{row.name}</h2>
							<p class="break-words text-slate-600">{uses(row)}</p>
							{#if row.accounts + row.suspended + row.pending_requests > 0}<p class="text-slate-700 tabular-nums">{num(row.accounts)} akun, {num(row.suspended)} ditangguhkan, {num(row.pending_requests)} pengajuan menunggu</p>{/if}
						</div>
						<div class="flex flex-wrap gap-2">
							{#if row.details_visible}<Button label="Lihat akun {row.name}" onclick={() => void view(row)}>Lihat akun</Button>{/if}
							{#if canWrite && domains.length > 0}
								<Button label="{row.shared_domain ? 'Ubah izin' : 'Izinkan memakai'} untuk {row.name}" onclick={() => openShare(row, domains)}>{row.shared_domain ? "Ubah izin" : "Izinkan memakai"}</Button>
							{/if}
						</div>
					</li>
				{/each}
			</ul>
		{/if}

		<Dialog open={sharing !== null} title="Izin memakai Google Workspace yayasan" description={sharing?.name} size="sm" onClose={() => (sharing = null)}>
			<form id="gws-share" class="space-y-4 text-sm" onsubmit={(e) => { e.preventDefault(); void share(); }}>
				{#if error}<Banner tone="danger">{error}</Banner>{/if}
				<p class="text-slate-700">Admin lembaga hanya bisa mengelola akun di domain dan unit ini. Akun lembaga lain tidak terlihat.</p>
				{#if sharing?.has_own_workspace}<Banner tone="info">Lembaga ini sudah memakai Google Workspace sendiri. Akun barunya tetap dibuat di sana.</Banner>{/if}
				<label class={fieldLabelClass}>
					<span class={fieldLabelTextClass}>Domain</span>
					<select class={controlClass} required bind:value={domain}>{#each domains as name (name)}<option value={name}>@{name}</option>{/each}</select>
				</label>
				<label class={fieldLabelClass}>
					<span class={fieldLabelTextClass}>Unit organisasi</span>
					<input class={controlClass} required list="gws-units" placeholder="/SMA" bind:value={unit} />
					<span class="mt-1 block text-slate-600">Unit yang belum ada dibuat di Google.</span>
				</label>
				<datalist id="gws-units">{#each units as path (path)}<option value={path}></option>{/each}</datalist>
			</form>
			{#snippet footer()}
				{#if sharing?.shared_domain}<span class="mr-auto"><Button variant="danger" disabled={saving} onclick={() => void stop()}>Hentikan izin</Button></span>{/if}
				<Button onclick={() => (sharing = null)}>Batal</Button>
				<Button variant="primary" loading={saving} onclick={() => (document.getElementById("gws-share") as HTMLFormElement | null)?.requestSubmit()}>Simpan izin</Button>
			{/snippet}
		</Dialog>
	{/snippet}
</ScreenFrame>

<Dialog open={viewing !== null} title="Akun Google {viewing?.name ?? ''}" description="Hanya untuk dilihat. Lembaga ini mengizinkan yayasan melihat daftarnya." size="lg" onClose={() => (viewing = null)}>
	{#if accountsError}<Banner tone="danger">{accountsError}</Banner>
	{:else if !accounts}<p class="py-6 text-center text-sm text-slate-600" role="status">Memuat akun…</p>
	{:else if accounts.length === 0}<p class="text-sm text-slate-600">Belum ada akun.</p>
	{:else}
		<ul class="divide-y divide-slate-200 rounded-lg border border-slate-200 text-sm">
			{#each accounts as account (account.id)}
				<li class="flex flex-wrap items-center gap-x-4 gap-y-1 px-4 py-2.5">
					<div class="min-w-0 flex-1 basis-52"><p class="font-medium text-slate-900">{account.full_name}</p><p class="break-all text-slate-600">{account.email}</p></div>
					<span class="text-slate-600">{[KIND_LABEL[account.kind], account.unit].filter(Boolean).join(", ")}</span>
					<StatusBadge value={account.status} tone={STATUS_TONE[account.status]} label={STATUS_LABEL[account.status]} />
				</li>
			{/each}
		</ul>
	{/if}
	{#snippet footer()}<Button onclick={() => (viewing = null)}>Tutup</Button>{/snippet}
</Dialog>
