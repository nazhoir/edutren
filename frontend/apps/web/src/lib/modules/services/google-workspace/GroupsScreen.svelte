<script lang="ts">
// Mailing groups and organizational units at Google.
import { onMount } from "svelte";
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
	Tabs,
} from "../../../shared/ui/index";
import {
	type Account,
	errorText,
	type Group,
	gws,
	type Member,
	type Overview,
	type OrgUnit,
	unitChoices,
	unitName,
} from "./api";
import ScreenFrame from "./ScreenFrame.svelte";

const { code }: { code: string; viewKey: string } = $props();
const api = gws(session.client);
const canWrite = $derived(!session.viewOnly(code));

let tab = $state("groups");
let groups = $state.raw<Group[]>([]);
let units = $state.raw<OrgUnit[]>([]);
let loading = $state(true);
let loadError = $state<string | null>(null);
let notice = $state<string | null>(null);

let form = $state<"group" | "link" | "unit" | null>(null);
let draft = $state({ name: "", email: "", description: "", parent: "/" });
let saving = $state(false);
let error = $state<string | null>(null);

let open = $state.raw<Group | null>(null);
let members = $state.raw<Member[]>([]);
let membersLoading = $state(false);
let memberError = $state<string | null>(null);
let memberQuery = $state("");
let matches = $state.raw<Account[]>([]);
let busyMember = $state<string | null>(null);
let removing = $state(false);
let deleteAtGoogle = $state(false);

async function load() {
	loading = true;
	loadError = null;
	try {
		if (tab === "groups") groups = await api.groups();
		else units = await api.orgUnits();
	} catch (e) {
		loadError = errorText(e, "Data dari Google gagal dimuat.");
	} finally {
		loading = false;
	}
}

function start(kind: "group" | "link" | "unit", root: string) {
	form = kind;
	error = null;
	draft = { name: "", email: "", description: "", parent: root };
}

async function save() {
	saving = true;
	error = null;
	notice = null;
	try {
		if (form === "unit") {
			await api.createOrgUnit(draft.name.trim(), draft.parent);
			notice = `Unit ${draft.name.trim()} dibuat di Google.`;
		} else if (form === "link") {
			const group = await api.linkGroup(draft.email.trim());
			notice = `Grup ${group.name} ditautkan.`;
		} else {
			await api.createGroup({
				name: draft.name.trim(),
				email: draft.email.trim(),
				description: draft.description.trim() || undefined,
			});
			notice = `Grup ${draft.name.trim()} dibuat di Google.`;
		}
		form = null;
		await load();
	} catch (e) {
		error = errorText(e, "Perubahan gagal disimpan di Google.");
	} finally {
		saving = false;
	}
}

async function readMembers(group: Group) {
	membersLoading = true;
	memberError = null;
	try {
		members = await api.members(group.id);
	} catch (e) {
		memberError = errorText(e, "Anggota grup gagal dimuat.");
	} finally {
		membersLoading = false;
	}
}

function openGroup(group: Group) {
	open = group;
	members = [];
	matches = [];
	memberQuery = "";
	removing = false;
	deleteAtGoogle = false;
	void readMembers(group);
}

let timer: ReturnType<typeof setTimeout> | undefined;
function searchAccounts() {
	clearTimeout(timer);
	const q = memberQuery.trim();
	if (q.length < 2) {
		matches = [];
		return;
	}
	timer = setTimeout(async () => {
		try {
			const page = await api.accounts({ q, status: "ACTIVE", limit: "10" });
			const inside = new Set(members.map((m) => m.email.toLowerCase()));
			matches = page.data.filter((a) => !inside.has(a.email));
		} catch (e) {
			memberError = errorText(e, "Akun gagal dicari.");
		}
	}, 300);
}

async function add(account: Account) {
	if (!open) return;
	busyMember = account.id;
	memberError = null;
	try {
		const res = await api.addMembers(open.id, [account.id]);
		const refused = res.failed[0];
		if (refused) memberError = refused.message;
		else matches = matches.filter((a) => a.id !== account.id);
		await readMembers(open);
	} catch (e) {
		memberError = errorText(e, "Anggota gagal ditambahkan.");
	} finally {
		busyMember = null;
	}
}

async function drop(member: Member) {
	const group = open;
	if (!group) return;
	const accepted = await confirmDialog({
		title: `Keluarkan ${member.full_name ?? member.email}?`,
		message: `Mereka tidak lagi menerima email yang dikirim ke ${group.email}.`,
		confirmLabel: "Keluarkan dari grup",
		tone: "danger",
	});
	if (!accepted) return;
	busyMember = member.id;
	memberError = null;
	try {
		await api.removeMember(group.id, member.id);
		members = members.filter((m) => m.id !== member.id);
	} catch (e) {
		memberError = errorText(e, "Anggota gagal dikeluarkan.");
	} finally {
		busyMember = null;
	}
}

async function removeGroup() {
	if (!open) return;
	saving = true;
	memberError = null;
	try {
		await api.removeGroup(open.id, deleteAtGoogle);
		notice = deleteAtGoogle
			? `Grup ${open.name} dihapus dari Google.`
			: `Grup ${open.name} dilepas dari Edutren dan tetap ada di Google.`;
		open = null;
		await load();
	} catch (e) {
		memberError = errorText(e, "Grup gagal dihapus.");
	} finally {
		saving = false;
	}
}

onMount(() => {
	void load();
	return () => clearTimeout(timer);
});
</script>

{#snippet actions(overview: Overview)}
	{#if canWrite}
		{#if tab === "groups"}
			{#if overview.connection?.owner === "OWN"}<Button icon="link" onclick={() => start("link", "/")}>Tautkan grup lama</Button>{/if}
			<Button variant="primary" icon="plus" onclick={() => start("group", "/")}>Buat grup</Button>
		{:else}
			<Button variant="primary" icon="plus" onclick={() => start("unit", overview.connection?.org_unit_path ?? "/")}>Buat unit</Button>
		{/if}
	{/if}
{/snippet}

<ScreenFrame {code} title="Grup dan unit" description="Grup menerima satu email untuk banyak orang. Unit organisasi menentukan layanan Google yang boleh dipakai." icon="users" {actions}>
	{#snippet children(overview)}
		<Tabs label="Bagian" active={tab} onChange={(key) => { tab = key; void load(); }} tabs={[{ key: "groups", label: "Grup" }, { key: "units", label: "Unit organisasi" }]} />
		{#if notice}<Banner tone="success" onDismiss={() => (notice = null)}>{notice}</Banner>{/if}
		{#if loadError}
			<Banner tone="danger" title="Data dari Google gagal dimuat">
				{loadError}
				{#snippet actions()}<Button onclick={() => void load()}>Coba lagi</Button>{/snippet}
			</Banner>
		{:else if loading && (tab === "groups" ? groups : units).length === 0}
			<p class="py-10 text-center text-sm text-slate-600" role="status">Memuat…</p>
		{:else if tab === "groups"}
			{#if groups.length === 0}
				<EmptyState icon="users" title="Belum ada grup" description="Buat grup seperti guru@{overview.connection?.domains[0] ?? 'sekolah.sch.id'} agar satu email sampai ke semua anggotanya." />
			{:else}
				<ul class="divide-y divide-slate-200 rounded-lg border border-slate-200 bg-white">
					{#each groups as group (group.id)}
						<li class="flex items-center gap-4 px-4 py-3 text-sm">
							<div class="min-w-0 flex-1">
								<p class="font-medium text-slate-900">{group.name}</p>
								<p class="break-all text-slate-600">{group.email}</p>
								{#if group.description}<p class="text-slate-600">{group.description}</p>{/if}
							</div>
							<Button label="Kelola grup {group.name}" onclick={() => openGroup(group)}>Kelola</Button>
						</li>
					{/each}
				</ul>
			{/if}
		{:else if units.length === 0}
			<EmptyState icon="layers" title="Belum ada unit organisasi" description="Pisahkan siswa dan pegawai dalam unit berbeda bila aturan Google keduanya berbeda." />
		{:else}
			<ul class="divide-y divide-slate-200 rounded-lg border border-slate-200 bg-white text-sm">
				{#each units as unit (unit.path)}
					<li class="flex min-h-11 flex-wrap items-center gap-x-4 px-4 py-2"><span class="font-medium text-slate-900">{unit.name}</span><span class="break-all text-slate-600">{unit.path}</span></li>
				{/each}
			</ul>
			<p class="text-sm text-slate-600">Memindahkan akun ke unit lain dilakukan dari tombol Kelola di daftar Akun.</p>
		{/if}

		<Dialog open={form !== null} title={form === "unit" ? "Buat unit organisasi" : form === "link" ? "Tautkan grup lama" : "Buat grup"} size="sm" onClose={() => (form = null)}>
			<form id="gws-form" class="space-y-4" onsubmit={(e) => { e.preventDefault(); void save(); }}>
				{#if error}<Banner tone="danger">{error}</Banner>{/if}
				{#if form !== "link"}
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Nama {form === "unit" ? "unit" : "grup"}</span>
						<input class={controlClass} required maxlength="100" bind:value={draft.name} />
					</label>
				{/if}
				{#if form === "unit"}
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Di dalam</span>
						<select class={controlClass} bind:value={draft.parent}>
							{#each unitChoices(units, overview.connection?.org_unit_path ?? "/") as path (path)}<option value={path}>{unitName(path)}</option>{/each}
						</select>
					</label>
				{:else}
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Alamat grup</span>
						<input class={controlClass} type="email" required placeholder="guru@{overview.connection?.domains[0] ?? 'sekolah.sch.id'}" bind:value={draft.email} />
					</label>
				{/if}
				{#if form === "group"}
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Keterangan (boleh kosong)</span>
						<input class={controlClass} maxlength="300" bind:value={draft.description} />
					</label>
				{/if}
			</form>
			{#snippet footer()}
				<Button onclick={() => (form = null)}>Batal</Button>
				<Button variant="primary" loading={saving} onclick={() => (document.getElementById("gws-form") as HTMLFormElement | null)?.requestSubmit()}>{form === "unit" ? "Buat unit" : form === "link" ? "Tautkan grup" : "Buat grup"}</Button>
			{/snippet}
		</Dialog>
	{/snippet}
</ScreenFrame>

{#if open}
	<Dialog open title={open.name} description={open.email} onClose={() => (open = null)}>
		<div class="space-y-4 text-sm">
			{#if memberError}<Banner tone="danger">{memberError}</Banner>{/if}
			{#if removing}
				<p class="text-slate-700">Pilih yang terjadi pada grup ini di Google.</p>
				<label class="flex min-h-11 cursor-pointer items-center gap-3"><input type="radio" class="size-5 accent-teal-700" name="remove-group" checked={!deleteAtGoogle} onchange={() => (deleteAtGoogle = false)} />Lepas dari Edutren saja, grup tetap berjalan</label>
				<label class="flex min-h-11 cursor-pointer items-center gap-3"><input type="radio" class="size-5 accent-teal-700" name="remove-group" checked={deleteAtGoogle} onchange={() => (deleteAtGoogle = true)} />Hapus juga di Google, alamatnya berhenti menerima email</label>
			{:else}
				{#if canWrite}
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Tambah anggota</span>
						<input class={controlClass} type="search" placeholder="Ketik minimal 2 huruf nama atau email" bind:value={memberQuery} oninput={searchAccounts} />
					</label>
					{#if matches.length > 0}
						<ul class="divide-y divide-slate-200 rounded-md border border-slate-200">
							{#each matches as account (account.id)}
								<li class="flex items-center gap-3 px-3 py-2">
									<span class="min-w-0 flex-1"><span class="block truncate font-medium text-slate-900">{account.full_name}</span><span class="block truncate text-slate-600">{account.email}</span></span>
									<Button loading={busyMember === account.id} label="Tambahkan {account.full_name}" onclick={() => void add(account)}>Tambahkan</Button>
								</li>
							{/each}
						</ul>
					{:else if memberQuery.trim().length >= 2}<p class="text-slate-600">Tidak ada akun aktif yang cocok, atau sudah menjadi anggota.</p>{/if}
				{/if}
				<div>
					<h3 class="mb-2 font-semibold text-slate-900">{membersLoading ? "Anggota" : `${members.length} anggota`}</h3>
					{#if membersLoading && members.length === 0}<p class="text-slate-600" role="status">Memuat anggota…</p>
					{:else if members.length === 0}<p class="text-slate-600">Grup ini belum punya anggota.</p>
					{:else}
						<ul class="max-h-80 divide-y divide-slate-200 overflow-y-auto rounded-md border border-slate-200">
							{#each members as member (member.id)}
								<li class="flex items-center gap-3 px-3 py-2">
									<span class="min-w-0 flex-1"><span class="block truncate font-medium text-slate-900">{member.full_name ?? member.email}</span>{#if member.full_name}<span class="block truncate text-slate-600">{member.email}</span>{/if}</span>
									{#if canWrite}<Button variant="ghost" loading={busyMember === member.id} label="Keluarkan {member.full_name ?? member.email}" onclick={() => void drop(member)}>Keluarkan</Button>{/if}
								</li>
							{/each}
						</ul>
					{/if}
				</div>
			{/if}
		</div>
		{#snippet footer()}
			{#if removing}
				<Button onclick={() => (removing = false)}>Batal</Button>
				<Button variant="danger" loading={saving} onclick={() => void removeGroup()}>{deleteAtGoogle ? "Hapus di Google" : "Lepas grup"}</Button>
			{:else}
				{#if canWrite}<span class="mr-auto"><Button variant="ghost" onclick={() => (removing = true)}>Hapus grup</Button></span>{/if}
				<Button onclick={() => (open = null)}>Tutup</Button>
			{/if}
		{/snippet}
	</Dialog>
{/if}
