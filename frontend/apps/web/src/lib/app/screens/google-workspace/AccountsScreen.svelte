<script lang="ts">
// The Google accounts of this workspace: make, link, reset, suspend.
import { onMount } from "svelte";
import { SvelteMap } from "svelte/reactivity";
import { session } from "#lib";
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
	Progress,
	StatusBadge,
} from "../../../shared/ui/index";
import AccountDialog from "./AccountDialog.svelte";
import {
	type Account,
	errorText,
	type Group,
	gws,
	KIND_LABEL,
	type Overview,
	type PasswordRow,
	STATUS_LABEL,
	STATUS_TONE,
} from "./api";
import CreateAccounts from "./CreateAccounts.svelte";
import LinkAccounts from "./LinkAccounts.svelte";
import PasswordList from "./PasswordList.svelte";
import ScreenFrame from "./ScreenFrame.svelte";

const { code }: { code: string; viewKey: string } = $props();
const api = gws(session.client);
const canWrite = $derived(!session.viewOnly(code));

let frame = $state<ScreenFrame | null>(null);
let rows = $state.raw<Account[]>([]);
let total = $state(0);
let cursor = $state<string | null>(null);
let loading = $state(true);
let loadingMore = $state(false);
let loadError = $state<string | null>(null);
let notice = $state<string | null>(null);
let failures = $state<string[]>([]);
let filter = $state({ q: "", kind: "", status: "", unit: "" });
const filtered = $derived(Object.values(filter).some((value) => value !== ""));

let creating = $state(false);
let linking = $state(false);
let open = $state.raw<Account | null>(null);
let passwords = $state.raw<PasswordRow[] | null>(null);
const picked = new SvelteMap<string, Account>();
let working = $state<{ label: string; done: number; of: number } | null>(null);
let groupChoice = $state.raw<Group[] | null>(null);
let groupId = $state("");
let groupError = $state<string | null>(null);

let request = 0;
async function load(more = false) {
	const mine = ++request;
	if (more) loadingMore = true;
	else loading = true;
	loadError = null;
	try {
		const page = await api.accounts({
			...filter,
			cursor: more ? (cursor ?? "") : "",
			limit: "50",
		});
		if (mine !== request) return;
		rows = more ? [...rows, ...page.data] : page.data;
		cursor = page.meta.next_cursor ?? null;
		total = page.meta.total ?? rows.length;
	} catch (e) {
		if (mine === request) loadError = errorText(e, "Akun gagal dimuat.");
	} finally {
		if (mine === request) {
			loading = false;
			loadingMore = false;
		}
	}
}

let timer: ReturnType<typeof setTimeout> | undefined;
function search() {
	clearTimeout(timer);
	timer = setTimeout(() => void load(), 300);
}

async function refresh(message?: string) {
	if (message) notice = message;
	picked.clear();
	await Promise.all([load(), frame?.reload()]);
}

function toggle(account: Account) {
	if (picked.has(account.id)) picked.delete(account.id);
	else picked.set(account.id, account);
}
const allPicked = $derived(
	rows.length > 0 && rows.every((row) => picked.has(row.id)),
);
function toggleAll() {
	const add = !allPicked;
	for (const row of rows)
		if (add) picked.set(row.id, row);
		else picked.delete(row.id);
}

/** One account after another, so one refusal by Google does not stop the rest. */
async function each(
	label: string,
	accounts: Account[],
	act: (account: Account) => Promise<void>,
): Promise<number> {
	failures = [];
	notice = null;
	const problems: string[] = [];
	working = { label, done: 0, of: accounts.length };
	for (const account of accounts) {
		try {
			await act(account);
		} catch (e) {
			problems.push(`${account.email}: ${errorText(e, "gagal")}`);
		}
		working = { ...working, done: working.done + 1 };
	}
	working = null;
	failures = problems;
	return accounts.length - problems.length;
}

async function resetPicked() {
	const accounts = [...picked.values()].filter((a) => a.status === "ACTIVE");
	if (accounts.length === 0) {
		notice = null;
		failures = ["Semua akun yang dipilih sedang ditangguhkan. Aktifkan dulu."];
		return;
	}
	const accepted = await confirmDialog({
		title: `Atur ulang ${accounts.length} kata sandi?`,
		message:
			"Kata sandi Google yang sekarang langsung tidak berlaku. Kata sandi sementaranya tampil sekali setelah selesai.",
		confirmLabel: "Atur ulang kata sandi",
		tone: "danger",
	});
	if (!accepted) return;
	const made: PasswordRow[] = [];
	await each("Mengatur ulang kata sandi", accounts, async (account) => {
		const res = await api.reset(account.id);
		made.push({
			full_name: account.full_name,
			email: account.email,
			unit: account.unit,
			password: res.temporary_password,
		});
	});
	if (made.length > 0) passwords = made;
	await refresh();
}

async function suspendPicked() {
	const accounts = [...picked.values()].filter((a) => a.status === "ACTIVE");
	if (accounts.length === 0) return;
	const accepted = await confirmDialog({
		title: `Tangguhkan ${accounts.length} akun?`,
		message:
			"Pemiliknya tidak bisa masuk ke Google sampai akun diaktifkan lagi. Email dan berkasnya tidak dihapus.",
		confirmLabel: "Tangguhkan akun",
		tone: "danger",
	});
	if (!accepted) return;
	const done = await each("Menangguhkan akun", accounts, async (account) => {
		await api.suspend(account.id);
	});
	await refresh(done > 0 ? `${done} akun ditangguhkan.` : undefined);
}

async function openGroups() {
	groupError = null;
	groupId = "";
	try {
		groupChoice = await api.groups();
	} catch (e) {
		failures = [errorText(e, "Daftar grup gagal dimuat.")];
	}
}

let addingToGroup = $state(false);
async function addToGroup() {
	const ids = [...picked.keys()];
	addingToGroup = true;
	groupError = null;
	try {
		let added = 0;
		const problems: string[] = [];
		for (let i = 0; i < ids.length; i += 50) {
			const res = await api.addMembers(groupId, ids.slice(i, i + 50));
			added += res.added;
			problems.push(...res.failed.map((f) => `${f.email}: ${f.message}`));
		}
		const name = groupChoice?.find((g) => g.id === groupId)?.name ?? "grup";
		failures = problems;
		notice = added > 0 ? `${added} akun ditambahkan ke ${name}.` : null;
		groupChoice = null;
		picked.clear();
	} catch (e) {
		groupError = errorText(e, "Anggota gagal ditambahkan.");
	} finally {
		addingToGroup = false;
	}
}

onMount(() => {
	void load();
	return () => clearTimeout(timer);
});
</script>

{#snippet actions(_: Overview)}
	{#if canWrite}
		<Button icon="link" onclick={() => (linking = true)}>Tautkan akun lama</Button>
		<Button variant="primary" icon="user-plus" onclick={() => (creating = true)}>Buat akun</Button>
	{/if}
{/snippet}

<ScreenFrame bind:this={frame} {code} title="Akun Google" description="Email Google siswa dan pegawai yang dikelola dari sini." icon="mail" {actions}>
	{#snippet children(overview)}
		{#if notice}<Banner tone="success" onDismiss={() => (notice = null)}>{notice}</Banner>{/if}
		{#if failures.length > 0}
			<Banner tone="danger" title={failures.length === 1 ? undefined : `${failures.length} akun gagal`} onDismiss={() => (failures = [])}>
				<ul class="space-y-1">{#each failures.slice(0, 10) as line (line)}<li class="break-words">{line}</li>{/each}</ul>
				{#if failures.length > 10}<p class="mt-1">dan {failures.length - 10} lainnya.</p>{/if}
			</Banner>
		{/if}

		<form class="grid grid-cols-2 gap-3 lg:grid-cols-4" onsubmit={(e) => { e.preventDefault(); void load(); }}>
			<label class="{fieldLabelClass} col-span-2 lg:col-span-1">
				<span class={fieldLabelTextClass}>Cari</span>
				<input class={controlClass} type="search" placeholder="Nama atau email" bind:value={filter.q} oninput={search} />
			</label>
			<label class={fieldLabelClass}>
				<span class={fieldLabelTextClass}>Pemilik</span>
				<select class={controlClass} bind:value={filter.kind} onchange={() => void load()}>
					<option value="">Semua</option>
					{#each Object.entries(KIND_LABEL) as [value, label] (value)}<option {value}>{label}</option>{/each}
				</select>
			</label>
			<label class={fieldLabelClass}>
				<span class={fieldLabelTextClass}>Status</span>
				<select class={controlClass} bind:value={filter.status} onchange={() => void load()}>
					<option value="">Semua</option>
					{#each Object.entries(STATUS_LABEL) as [value, label] (value)}<option {value}>{label}</option>{/each}
				</select>
			</label>
			<label class="{fieldLabelClass} col-span-2 lg:col-span-1">
				<span class={fieldLabelTextClass}>Kelas atau jabatan</span>
				<input class={controlClass} type="search" placeholder="Misalnya 7 atau Guru" bind:value={filter.unit} oninput={search} />
			</label>
		</form>

		{#if working}
			<div class="rounded-lg border border-slate-200 bg-white p-4" role="status">
				<Progress label="{working.label}: {working.done} dari {working.of}" value={working.done} max={working.of} />
			</div>
		{:else if picked.size > 0}
			<div class="sticky top-2 z-10 flex flex-wrap items-center gap-2 rounded-lg border border-teal-300 bg-teal-50 p-3" role="region" aria-label="Tindakan untuk akun terpilih">
				<p class="mr-auto text-sm font-medium text-teal-900" aria-live="polite">{picked.size} akun dipilih</p>
				<Button icon="key" onclick={() => void resetPicked()}>Atur ulang kata sandi</Button>
				<Button icon="users" onclick={() => void openGroups()}>Tambah ke grup</Button>
				<Button variant="danger" onclick={() => void suspendPicked()}>Tangguhkan</Button>
				<Button variant="ghost" onclick={() => picked.clear()}>Batal pilih</Button>
			</div>
		{/if}

		{#if loadError}
			<Banner tone="danger" title="Akun gagal dimuat">
				{loadError}
				{#snippet actions()}<Button onclick={() => void load()}>Coba lagi</Button>{/snippet}
			</Banner>
		{:else if loading && rows.length === 0}
			<p class="py-10 text-center text-sm text-slate-600" role="status">Memuat akun…</p>
		{:else if rows.length === 0 && filtered}
			<EmptyState icon="search" title="Tidak ada akun yang cocok" description="Periksa ejaan atau longgarkan saringannya." />
		{:else if rows.length === 0}
			<EmptyState icon="mail" title="Belum ada akun di sini" description="Buat email untuk siswa dan pegawai sekaligus, atau tautkan email Google yang sudah mereka pakai.">
				{#if canWrite}
					<Button onclick={() => (linking = true)}>Tautkan akun lama</Button>
					<Button variant="primary" onclick={() => (creating = true)}>Buat akun</Button>
				{/if}
			</EmptyState>
		{:else}
			<div class="overflow-hidden rounded-lg border border-slate-200 bg-white" aria-busy={loading}>
				<div class="flex min-h-11 items-center gap-3 border-b border-slate-200 bg-slate-50 px-4 text-sm text-slate-700">
					{#if canWrite}
						<label class="flex min-h-11 cursor-pointer items-center gap-3">
							<input type="checkbox" class="size-5 accent-teal-700" checked={allPicked} indeterminate={picked.size > 0 && !allPicked} onchange={toggleAll} />
							Pilih yang tampil
						</label>
					{/if}
					<span class="ml-auto tabular-nums" aria-live="polite">{total} akun{overview.counts.suspended > 0 && !filtered ? `, ${overview.counts.suspended} ditangguhkan` : ""}</span>
				</div>
				<ul class="divide-y divide-slate-200">
					{#each rows as row (row.id)}
						<li class="flex items-center gap-3 px-4 py-2.5 text-sm">
							{#if canWrite}
								<label class="-my-2 -ml-3 grid size-11 shrink-0 cursor-pointer place-items-center">
									<input type="checkbox" class="size-5 accent-teal-700" checked={picked.has(row.id)} onchange={() => toggle(row)} aria-label="Pilih {row.full_name}, {row.email}" />
								</label>
							{/if}
							<div class="min-w-0 flex-1 lg:grid lg:grid-cols-[minmax(0,2fr)_minmax(0,1fr)_minmax(0,1fr)] lg:items-center lg:gap-4">
								<div class="min-w-0">
									<p class="truncate font-medium text-slate-900">{row.full_name}</p>
									<p class="truncate text-slate-600" title={row.email}>{row.email}</p>
								</div>
								<p class="truncate text-slate-600">{[KIND_LABEL[row.kind], row.unit].filter(Boolean).join(", ")}</p>
								<div class="mt-1 lg:mt-0">
									<StatusBadge value={row.status} tone={STATUS_TONE[row.status]} label={STATUS_LABEL[row.status]} />
									{#if row.departed_at && row.status === "ACTIVE"}
										<span class="block text-xs text-slate-600">{row.keep_active ? "Sudah keluar, tetap diaktifkan" : "Sudah keluar"}</span>
									{/if}
								</div>
							</div>
							<Button label="Kelola akun {row.full_name}" onclick={() => (open = row)}>Kelola</Button>
						</li>
					{/each}
				</ul>
				{#if cursor}
					<div class="border-t border-slate-200 p-3 text-center">
						<Button loading={loadingMore} onclick={() => void load(true)}>Tampilkan akun berikutnya</Button>
					</div>
				{/if}
			</div>
		{/if}

		{#if creating}
			<CreateAccounts {overview} onClose={(made) => { creating = false; if (made > 0) void refresh(`${made} akun dibuat di Google.`); }} />
		{/if}
		{#if linking}
			<LinkAccounts onClose={(linked) => { linking = false; if (linked > 0) void refresh(`${linked} akun ditautkan.`); }} />
		{/if}
		{#if open}
			<AccountDialog account={open} {canWrite} onClose={(message) => { open = null; if (message) void refresh(message); }} />
		{/if}
	{/snippet}
</ScreenFrame>

<Dialog open={passwords !== null} title="Kata sandi sementara" size="lg" onClose={() => (passwords = null)}>
	{#if passwords}<PasswordList rows={passwords} />{/if}
	{#snippet footer()}<Button onclick={() => (passwords = null)}>Sudah dicatat, tutup</Button>{/snippet}
</Dialog>

<Dialog open={groupChoice !== null} title="Tambah {picked.size} akun ke grup" size="sm" onClose={() => (groupChoice = null)}>
	{#if groupError}<div class="mb-3"><Banner tone="danger">{groupError}</Banner></div>{/if}
	{#if groupChoice?.length === 0}
		<p class="text-sm text-slate-700">Belum ada grup. Buat dulu di layar Grup dan unit.</p>
	{:else}
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Grup</span>
			<select class={controlClass} bind:value={groupId}>
				<option value="" disabled>Pilih grup</option>
				{#each groupChoice ?? [] as group (group.id)}<option value={group.id}>{group.name} ({group.email})</option>{/each}
			</select>
		</label>
	{/if}
	{#snippet footer()}
		<Button onclick={() => (groupChoice = null)}>Batal</Button>
		<Button variant="primary" disabled={!groupId} loading={addingToGroup} onclick={() => void addToGroup()}>Tambah ke grup</Button>
	{/snippet}
</Dialog>
