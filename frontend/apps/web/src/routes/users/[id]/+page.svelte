<script lang="ts">
import { controlClass } from "../../../lib/shared/ui/form/control";
// User details & personal files (Photo, KTP, KK, birth certificate, diploma).

import {
	EdutrenApiError,
	type ManagedUser,
	type RoleSpec,
} from "@edutren/api-client";
import { onMount } from "svelte";
import { session } from "#lib";
import { goto } from "$app/navigation";
import { page } from "$app/state";
import GoogleAccountsPanel from "../../../lib/modules/services/google-workspace/GoogleAccountsPanel.svelte";
import { gotoLogin } from "../../../lib/app/shell/navigation";
import OneTimeLink from "../../../lib/app/data/OneTimeLink.svelte";
import EntityPicker from "../../../lib/app/data/EntityPicker.svelte";
import PersonDocumentsCard from "../../../lib/app/settings/PersonDocumentsCard.svelte";
import { maskNik } from "../../../lib/shared/core/format";
import { roleByCode } from "../../../lib/shared/core/permissions";
import { moduleByCode } from "../../../lib/modules/registry";
import Avatar from "../../../lib/shared/ui/Avatar.svelte";
import Banner from "../../../lib/shared/ui/Banner.svelte";
import Button from "../../../lib/shared/ui/Button.svelte";
import Dialog from "../../../lib/shared/ui/Dialog.svelte";
import EmptyState from "../../../lib/shared/ui/EmptyState.svelte";
import PageHeader from "../../../lib/shared/ui/PageHeader.svelte";
import StatusBadge from "../../../lib/shared/ui/StatusBadge.svelte";

const userId = $derived(page.params.id ?? "");

let user = $state<ManagedUser | null>(null);
/// All of the user's assignments in the active workspace; one person may have several roles.
let memberships = $state<ManagedUser[]>([]);
let roles = $state<RoleSpec[]>([]);
let personId = $state<string | null>(null);
let birthPlace = $state<string | null>(null);
let birthDate = $state<string | null>(null);
let photoUrl = $state<string | null>(null);
let loading = $state(true);
let error = $state<string | null>(null);
let notice = $state<string | null>(null);
let oneTimeLink = $state<{ url: string; label: string } | null>(null);
let askingReset = $state(false);
let creatingReset = $state(false);
let roleToAdd = $state("");
let addingRole = $state(false);
let busyMembership = $state<string | null>(null);
let linking = $state(false);
let linkTo = $state<string | null>(null);
let savingLink = $state(false);
let linkError = $state<string | null>(null);
let removingMembership = $state<ManagedUser | null>(null);

const assignedRoles = $derived(
	new Set(memberships.map((membership) => membership.role_code)),
);
const addableRoles = $derived(
	roles.filter((role) => !assignedRoles.has(role.code)),
);

/// Module roles (not core/custom) are changed from their module's screen, not here.
function roleModuleLabel(code: string): string | null {
	const module = roleByCode(code).module;
	if (!module) return null;
	return moduleByCode(module)?.label ?? module;
}

/// Role labels from the workspace catalog (including custom roles) so raw codes
/// are never shown to users.
const roleLabels = $derived(
	new Map(roles.map((role) => [role.code, role.label] as const)),
);
function roleLabel(code: string): string {
	return roleLabels.get(code) ?? roleByCode(code).label;
}

async function load() {
	if (!session.hasSession()) {
		await gotoLogin();
		return;
	}
	loading = true;
	error = null;
	try {
		const [uList, rList, customs] = await Promise.all([
			session.client.listUsers({ portal: true }),
			session.client.listRoles(),
			session.client.listCustomRoles().catch(() => null),
		]);
		let mergedRoles = [...rList];
		for (const cr of customs ?? []) {
			if (!mergedRoles.some((role) => role.code === cr.code)) {
				mergedRoles.push({
					code: cr.code,
					label: `${cr.label} (kustom)`,
					module: null,
				});
			}
		}
		roles = mergedRoles;
		memberships = uList.filter((entry) => entry.user_id === userId);
		user = memberships[0] ?? null;
		if (!addableRoles.some((role) => role.code === roleToAdd)) {
			roleToAdd = addableRoles[0]?.code ?? "";
		}
		personId = user?.person_id ?? null;
		if (user?.nik) {
			const person = await session.client
				.personLookupByNik(user.nik)
				.catch(() => null);
			personId ??= person?.id ?? null;
			birthPlace = person?.birth_place ?? null;
			birthDate = person?.birth_date ?? null;
		}
	} catch (err) {
		error =
			err instanceof EdutrenApiError
				? err.message
				: "Gagal memuat profil pengguna.";
	} finally {
		loading = false;
	}
}

async function changeRole(membership: ManagedUser, newRole: string) {
	if (membership.role_code === newRole) return;
	error = null;
	notice = null;
	busyMembership = membership.membership_id;
	try {
		await session.client.updateMembershipRole(
			membership.membership_id,
			newRole,
		);
		notice = `Peran diperbarui menjadi ${roleLabel(newRole)}; peran lain tetap tersimpan.`;
		await load();
	} catch (err) {
		error =
			err instanceof EdutrenApiError ? err.message : "Gagal mengubah peran.";
	} finally {
		busyMembership = null;
	}
}

async function addRole() {
	if (!user || !roleToAdd) return;
	error = null;
	notice = null;
	addingRole = true;
	try {
		const added = await session.client.addMembershipRole(
			user.user_id,
			roleToAdd,
		);
		notice = `Peran ${roleLabel(added.role_code)} ditambahkan; peran lama tetap tersimpan.`;
		roleToAdd = "";
		await load();
	} catch (err) {
		error =
			err instanceof EdutrenApiError ? err.message : "Gagal menambah peran.";
	} finally {
		addingRole = false;
	}
}

async function removeRole() {
	const membership = removingMembership;
	if (!membership) return;
	error = null;
	notice = null;
	busyMembership = membership.membership_id;
	try {
		await session.client.removeMembership(membership.membership_id);
		removingMembership = null;
		notice = `Peran ${roleLabel(membership.role_code)} dilepas; peran lain tetap tersimpan.`;
		await load();
	} catch (err) {
		error =
			err instanceof EdutrenApiError ? err.message : "Gagal melepas peran.";
	} finally {
		busyMembership = null;
	}
}

async function linkPerson() {
	if (!user || !linkTo) {
		linkError = "Pilih orangnya dulu.";
		return;
	}
	linkError = null;
	notice = null;
	savingLink = true;
	try {
		await session.client.linkUserPerson(user.user_id, linkTo);
		linking = false;
		notice = `Akun ${user.full_name} sudah terhubung ke datanya.`;
		await load();
	} catch (err) {
		linkError =
			err instanceof EdutrenApiError
				? err.message
				: "Gagal menghubungkan akun.";
	} finally {
		savingLink = false;
	}
}

const SSO_LABELS = {
	GOOGLE: "Google",
	MICROSOFT: "Microsoft",
	EDUTREN: "SSO Edutren",
} as const;

async function createReset() {
	if (!user) return;
	error = null;
	notice = null;
	oneTimeLink = null;
	creatingReset = true;
	try {
		const res = await session.client.createPasswordReset(user.user_id);
		oneTimeLink = {
			url: `${window.location.origin}/reset-password/${encodeURIComponent(res.reset_token)}`,
			label: "Link kata sandi baru",
		};
		notice = `Link kata sandi baru untuk ${user.full_name} berlaku 24 jam.`;
	} catch (err) {
		error =
			err instanceof EdutrenApiError
				? err.message
				: "Gagal membuat link kata sandi.";
	} finally {
		creatingReset = false;
		askingReset = false;
	}
}

async function resendActivation() {
	if (!user) return;
	error = null;
	notice = null;
	oneTimeLink = null;
	try {
		const res = await session.client.reissueActivation(user.user_id);
		oneTimeLink = {
			url: `${window.location.origin}/activate?token=${encodeURIComponent(res.activation_token)}`,
			label: "Link aktivasi",
		};
		notice = "Link aktivasi baru berlaku 7 hari.";
		await load();
	} catch (err) {
		error =
			err instanceof EdutrenApiError
				? err.message
				: "Gagal menerbitkan tautan aktivasi.";
	}
}

onMount(() => {
	void load();
});
</script>

<svelte:head>
	<title>{user?.full_name ?? "Detail pengguna"} · Edutren</title>
</svelte:head>

<PageHeader
	title={user?.full_name ?? "Detail pengguna"}
	description={user ? `${user.email ?? "Tanpa e-mail"} · ${memberships.map((membership) => roleLabel(membership.role_code)).join(", ")}` : ""}
	icon="user"
	crumbs={[
		{ label: "Admin", href: "/" },
		{ label: "Pengguna", href: "/users" },
		{ label: user?.full_name ?? "Detail" },
	]}
>
	{#snippet actions()}
		<Button href="/users" icon="arrow-left">Kembali</Button>
		{#if user && !user.is_active}
			<Button variant="primary" icon="send" onclick={() => void resendActivation()}>Kirim ulang undangan</Button>
		{:else if user && user.user_id !== session.userId}
			<Button icon="key" onclick={() => (askingReset = true)}>Atur ulang kata sandi</Button>
		{/if}
	{/snippet}
</PageHeader>

{#if error}
	<div class="mb-4"><Banner tone="danger">{error}</Banner></div>
{/if}
{#if notice}
	<div class="mb-4">
		<Banner tone="success">
			<p>{notice}</p>
			{#if oneTimeLink}
				<div class="mt-3"><OneTimeLink {...oneTimeLink} /></div>
			{/if}
		</Banner>
	</div>
{/if}

{#if loading}
	<p class="py-12 text-center text-sm text-slate-500">Memuat profil pengguna…</p>
{:else if !user}
	<EmptyState icon="user" title="Pengguna tidak ditemukan" description="Pengguna ini tidak berada pada ruang kerja aktif.">
		{#snippet children()}<Button href="/users">Kembali ke daftar pengguna</Button>{/snippet}
	</EmptyState>
{:else}
	<div class="grid gap-4 lg:grid-cols-3">
		<section class="rounded-lg border border-slate-200 bg-white p-4">
			<div class="flex items-center gap-3">
				{#if photoUrl}
					<img src={photoUrl} alt={user.full_name} width="48" height="48" class="size-12 rounded-full border border-slate-200 object-cover" />
				{:else}
					<Avatar name={user.full_name} size="lg" />
				{/if}
				<div class="min-w-0">
					<p class="truncate font-semibold text-slate-900">{user.full_name}</p>
					<p class="truncate text-xs text-slate-500">{user.email ?? "-"}</p>
					<div class="mt-1"><StatusBadge value={user.is_active ? "ACTIVE" : "INVITED"} /></div>
				</div>
			</div>

			<dl class="mt-4 space-y-1.5 text-sm">
				<div class="flex justify-between gap-2">
					<dt class="text-slate-500">NIK</dt>
					<dd class="font-mono text-slate-800">{user.nik ? maskNik(user.nik) : "Belum terhubung"}</dd>
				</div>
				<div class="flex justify-between gap-2">
					<dt class="text-slate-500">Data orang</dt>
					<dd class="text-right text-slate-800">{user.person_name ?? "Belum terhubung"}</dd>
				</div>
				{#if birthPlace || birthDate}
					<div class="flex justify-between gap-2">
						<dt class="text-slate-500">Kelahiran</dt>
						<dd class="text-right text-slate-800">{[birthPlace, birthDate].filter(Boolean).join(", ")}</dd>
					</div>
				{/if}
			</dl>
			{#if !user.person_id}
				<p class="mt-3 text-xs text-amber-800">
					Presensi, cuti, slip gaji, dan nilai miliknya belum bisa tampil. Akun terhubung sendiri bila NIK-nya sama dengan data pegawai atau siswa.
				</p>
			{/if}
			<div class="mt-3">
				<Button
					size="sm"
					icon="link"
					onclick={() => {
						linkTo = user?.person_id ?? null;
						linkError = null;
						linking = true;
					}}
				>{user.person_id ? "Ganti data orang" : "Hubungkan ke data orang"}</Button>
			</div>
		</section>

		<section class="rounded-lg border border-slate-200 bg-white p-4 lg:col-span-2">
			<h2 class="text-sm font-semibold text-slate-900">Peran pada ruang kerja aktif</h2>
			<p class="mt-1 text-xs text-slate-500">
				{session.activeContext?.workspace_name} · satu orang boleh memegang beberapa peran sekaligus
			</p>
			<div class="mt-3 space-y-3">
				{#if memberships.length === 0}
					<p class="text-sm text-slate-500">Belum ada peran pada ruang kerja ini.</p>
				{/if}
				<ul class="space-y-2">
					{#each memberships as membership, index (membership.membership_id)}
						{@const moduleLabel = roleModuleLabel(membership.role_code)}
						<li class="rounded-md border border-slate-200 p-3">
							<div class="flex flex-wrap items-end gap-2">
								<label class="block min-w-0 flex-1 text-sm">
									<span class="mb-1 block font-medium text-slate-800">Peran {index + 1}</span>
									{#if moduleLabel || membership.is_portal}
										<select value={membership.role_code} disabled class={controlClass}>
											<option value={membership.role_code}>
												{roleLabel(membership.role_code)}
											</option>
										</select>
									{:else}
										<select
											value={membership.role_code}
											disabled={busyMembership === membership.membership_id}
											onchange={(e) => void changeRole(membership, e.currentTarget.value)}
											class={controlClass}
										>
											{#each roles as r (r.code)}
												<option value={r.code}>{r.label} ({r.code})</option>
											{/each}
										</select>
									{/if}
								</label>
								{#if !membership.is_portal}
									<Button
										size="sm"
										variant="ghost"
										icon="trash"
										disabled={busyMembership === membership.membership_id}
										onclick={() => (removingMembership = membership)}
									>Lepas peran</Button>
								{/if}
							</div>
							<p class="mt-2 text-xs text-slate-600">{roleByCode(membership.role_code).description}</p>
							{#if membership.is_portal}
								<p class="mt-1 text-xs text-slate-600">Akun portal; aksesnya mengikuti data siswa dan wali.</p>
							{:else if moduleLabel}
								<p class="mt-1 text-xs text-amber-700">
									Peran ini dikelola modul {moduleLabel}; ubah penugasannya di layar modul tersebut.
								</p>
							{/if}
						</li>
					{/each}
				</ul>

				{#if addableRoles.length > 0}
					<div class="rounded-md border border-dashed border-slate-300 p-3">
						<div class="flex flex-wrap items-end gap-2">
							<label class="block min-w-0 flex-1 text-sm">
								<span class="mb-1 block font-medium text-slate-800">Tambah peran lain</span>
								<select bind:value={roleToAdd} class={controlClass}>
									{#each addableRoles as r (r.code)}
										<option value={r.code}>{r.label}</option>
									{/each}
								</select>
							</label>
							<Button
								variant="primary"
								loading={addingRole}
								disabled={!roleToAdd}
								onclick={() => void addRole()}
							>Tambah</Button>
						</div>
						<p class="mt-2 text-xs text-slate-500">
							Hanya peran inti &amp; kustom. Peran milik modul (mis. Guru, Staf Tata Usaha)
							ditugaskan dari layar modulnya.
						</p>
					</div>
				{:else}
					<p class="rounded-md border border-dashed border-slate-300 p-3 text-xs text-slate-500">
						Tidak ada peran inti/kustom lain yang bisa ditambahkan pada ruang kerja ini.
					</p>
				{/if}
			</div>
		</section>
	</div>

	{#if session.enabledModules.includes("google_workspace")}
		<div class="mt-4"><GoogleAccountsPanel {userId} /></div>
	{/if}

	{#if personId}
		<div class="mt-4">
			<PersonDocumentsCard {personId} canVerify={true} onPhotoChange={(url) => (photoUrl = url)} />
		</div>
	{/if}

	<Dialog
		open={linking}
		title="Hubungkan akun ke data orang"
		size="sm"
		description="{user.full_name} akan melihat presensi, cuti, slip gaji, atau nilai milik orang yang dipilih."
		onClose={() => (linking = false)}
	>
		{#if linkError}<div class="mb-3"><Banner tone="danger">{linkError}</Banner></div>{/if}
		<label for="link-person" class="mb-1 block text-sm font-medium text-slate-800">Pegawai, siswa, atau wali</label>
		<EntityPicker id="link-person" table="core_persons" value={linkTo} label="Pegawai, siswa, atau wali" onChange={(value) => (linkTo = value)} />
		{#snippet footer()}
			<Button onclick={() => (linking = false)}>Batal</Button>
			<Button variant="primary" loading={savingLink} onclick={() => void linkPerson()}>Hubungkan</Button>
		{/snippet}
	</Dialog>

	<Dialog
		open={askingReset}
		title="Atur ulang kata sandi"
		size="sm"
		description="Buat link untuk {user.full_name}. Anda tidak melihat kata sandinya; pemilik akun memilihnya sendiri."
		onClose={() => (askingReset = false)}
	>
		<ul class="list-disc space-y-1 pl-5 text-sm text-slate-600">
			<li>Link berlaku 24 jam dan sekali pakai. Link yang dikirim sebelumnya tidak berlaku lagi.</li>
			<li>Setelah kata sandi diganti, semua perangkat pemilik akun dikeluarkan.</li>
			{#if user.sso_provider}
				<li>Akun ini biasa masuk lewat {SSO_LABELS[user.sso_provider]}. Kata sandi baru ini hanya untuk Edutren.</li>
			{/if}
		</ul>
		{#snippet footer()}
			<Button onclick={() => (askingReset = false)}>Batal</Button>
			<Button variant="primary" loading={creatingReset} onclick={() => void createReset()}>Buat link</Button>
		{/snippet}
	</Dialog>

	<Dialog
		open={!!removingMembership}
		title="Lepas peran"
		size="sm"
		description={removingMembership
			? `${removingMembership.full_name} tidak lagi memakai peran ${roleLabel(removingMembership.role_code)} pada ${session.activeContext?.workspace_name ?? "ruang kerja ini"}. Peran lain tetap tersimpan.`
			: ""}
		onClose={() => (removingMembership = null)}
	>
		{#snippet children()}
			<p class="text-sm text-slate-600">
				Penugasan ini diakhiri, bukan dihapus, sehingga riwayatnya tetap tersimpan di audit.
			</p>
		{/snippet}
		{#snippet footer()}
			<Button onclick={() => (removingMembership = null)}>Batal</Button>
			<Button
				variant="danger"
				loading={busyMembership === removingMembership?.membership_id}
				onclick={() => void removeRole()}
			>Lepas peran</Button>
		{/snippet}
	</Dialog>
{/if}
