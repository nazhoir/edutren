<script lang="ts">
// Workspace users & assignments.
import {
	EdutrenApiError,
	type ManagedUser,
	type RoleSpec,
} from "@edutren/api-client";
import { inviteUserSchema } from "@edutren/schemas";
import { session } from "#lib";
import OneTimeLink from "../../lib/app/data/OneTimeLink.svelte";
import { maskNik } from "../../lib/shared/core/format";
import { roleByCode } from "../../lib/shared/core/permissions";
import ActAsButton from "../../lib/app/people/ActAsButton.svelte";
import PersonAvatar from "../../lib/app/people/PersonAvatar.svelte";
import Banner from "../../lib/shared/ui/Banner.svelte";
import Button from "../../lib/shared/ui/Button.svelte";
import Dialog from "../../lib/shared/ui/Dialog.svelte";
import EmptyState from "../../lib/shared/ui/EmptyState.svelte";
import {
	controlClass,
	controlMonoClass,
	searchClass,
} from "../../lib/shared/ui/form/control";
import Icon from "../../lib/shared/ui/Icon.svelte";
import PageHeader from "../../lib/shared/ui/PageHeader.svelte";
import StatusBadge from "../../lib/shared/ui/StatusBadge.svelte";
import Tabs from "../../lib/shared/ui/Tabs.svelte";

let roles = $state<RoleSpec[]>([]);
let users = $state<ManagedUser[]>([]);
let loading = $state(true);
let errorMessage = $state<string | null>(null);
let notice = $state<string | null>(null);

let tab = $state("");
let search = $state("");
let roleFilter = $state("");
let inviting = $state(false);
let fullName = $state("");
let nik = $state("");
let email = $state("");
let roleCode = $state("");
let lookupHint = $state<string | null>(null);
let submitting = $state(false);
let activationLink = $state<string | null>(null);

interface PersonRow {
	user_id: string;
	full_name: string;
	email?: string | null;
	nik?: string | null;
	is_active: boolean;
	is_portal: boolean;
	person_id?: string | null;
	memberships: ManagedUser[];
}

/// One row per person: all their roles in the active workspace are shown
/// as labels, not one row per assignment.
const people = $derived.by(() => {
	const grouped = new Map<string, PersonRow>();
	for (const user of users) {
		const person = grouped.get(user.user_id);
		if (person) {
			person.memberships.push(user);
			// Someone who also works here belongs with the staff.
			person.is_portal &&= Boolean(user.is_portal);
		} else {
			grouped.set(user.user_id, {
				user_id: user.user_id,
				full_name: user.full_name,
				email: user.email,
				nik: user.nik,
				is_active: user.is_active,
				is_portal: Boolean(user.is_portal),
				person_id: user.person_id,
				memberships: [user],
			});
		}
	}
	return [...grouped.values()];
});
const staff = $derived(people.filter((p) => !p.is_portal));
const portalCount = $derived(people.length - staff.length);
const activeCount = $derived(staff.filter((p) => p.is_active).length);
const invitedCount = $derived(people.filter((p) => !p.is_active).length);
/// A school can have thousands of parent accounts; the page draws them in steps.
const PAGE = 100;
let shown = $state(PAGE);
/// Role labels from the workspace catalog (including custom roles) so raw codes
/// are never shown to users.
const roleLabels = $derived(
	new Map(roles.map((role) => [role.code, role.label] as const)),
);
function roleLabel(code: string): string {
	return roleLabels.get(code) ?? roleByCode(code).label;
}
/// The role filter uses roles that actually exist in the data, including module roles.
const roleFilterOptions = $derived.by(() => {
	const codes = [...new Set(users.map((user) => user.role_code))];
	return codes
		.map((code) => ({ code, label: roleLabel(code) }))
		.sort((a, b) => a.label.localeCompare(b.label, "id"));
});

const filteredPeople = $derived.by(() => {
	const q = search.trim().toLowerCase();
	return people.filter((person) => {
		if (tab === "ACTIVE" && (!person.is_active || person.is_portal))
			return false;
		if (tab === "INVITED" && person.is_active) return false;
		if (tab === "PORTAL" && !person.is_portal) return false;
		if (
			roleFilter &&
			!person.memberships.some((m) => m.role_code === roleFilter)
		)
			return false;
		if (!q) return true;
		return (
			person.full_name.toLowerCase().includes(q) ||
			(person.email ?? "").toLowerCase().includes(q) ||
			(person.nik ?? "").includes(q)
		);
	});
});

function describe(err: unknown): string {
	return err instanceof EdutrenApiError
		? err.message
		: "Gagal terhubung ke server.";
}

async function load() {
	loading = true;
	errorMessage = null;
	try {
		const [rList, uList, customs] = await Promise.all([
			session.client.listRoles(),
			session.client.listUsers({ portal: true }),
			session.client.listCustomRoles().catch(() => null),
		]);
		let mergedRoles = [...rList];
		if (customs) {
			for (const cr of customs) {
				if (!mergedRoles.some((x) => x.code === cr.code)) {
					mergedRoles.push({
						code: cr.code,
						label: `${cr.label} (kustom)`,
						module: null,
					});
				}
			}
		}
		roles = mergedRoles;
		if (!roleCode || !roles.some((role) => role.code === roleCode)) {
			// The first role is the administrator: that is a choice, never a default.
			roleCode = roles.length === 1 ? (roles[0]?.code ?? "") : "";
		}
		users = uList;
	} catch (err) {
		errorMessage = describe(err);
	} finally {
		loading = false;
	}
}

$effect(() => {
	if (session.hydrated && session.authenticated) {
		void load();
	}
});

async function checkNik() {
	const trimmed = nik.trim();
	lookupHint = null;
	if (!/^\d{16}$/.test(trimmed)) return;
	try {
		const person = await session.client.personLookupByNik(trimmed);
		if (person?.full_name) {
			fullName = person.full_name;
			lookupHint = `Data orang ditemukan: ${person.full_name}.`;
		} else {
			lookupHint = "NIK ini belum terdaftar. Isi nama lengkapnya.";
		}
	} catch {
		lookupHint = "NIK tidak dapat dicek sekarang. Isi nama lengkapnya sendiri.";
	}
}

async function handleInvite(event: SubmitEvent) {
	event.preventDefault();
	errorMessage = null;
	notice = null;
	activationLink = null;

	const parsed = inviteUserSchema.safeParse({
		full_name: fullName.trim(),
		nik: nik.trim(),
		email: email.trim(),
		role_code: roleCode,
	});
	if (!parsed.success) {
		errorMessage =
			parsed.error.issues[0]?.message ?? "Periksa kembali isian undangan.";
		return;
	}

	submitting = true;
	try {
		const res = await session.client.inviteUser(parsed.data);
		const origin = typeof window === "undefined" ? "" : window.location.origin;
		activationLink = `${origin}/activate?token=${encodeURIComponent(res.activation_token)}`;
		notice = `Undangan untuk ${parsed.data.email} dibuat. Bagikan tautan aktivasi sekali pakai (berlaku 7 hari).`;
		fullName = "";
		nik = "";
		email = "";
		lookupHint = null;
		inviting = false;
		await load();
	} catch (err) {
		errorMessage = describe(err);
	} finally {
		submitting = false;
	}
}

async function handleResend(person: PersonRow) {
	errorMessage = null;
	notice = null;
	activationLink = null;
	try {
		const res = await session.client.reissueActivation(person.user_id);
		const origin = typeof window === "undefined" ? "" : window.location.origin;
		activationLink = `${origin}/activate?token=${encodeURIComponent(res.activation_token)}`;
		notice = `Tautan aktivasi baru untuk ${person.email ?? person.full_name}.`;
		await load();
	} catch (err) {
		errorMessage = describe(err);
	}
}
</script>

<svelte:head>
	<title>Pengguna &amp; penugasan · Edutren</title>
</svelte:head>

<PageHeader
	title="Pengguna & penugasan"
	description="Setiap akun terhubung ke satu NIK; pengguna dapat bertugas di beberapa lembaga dan memegang beberapa peran. Buka detail pengguna untuk menambah atau melepas peran."
	icon="users"
	crumbs={[{ label: "Admin", href: "/" }, { label: "Pengguna" }]}
>
	{#snippet actions()}
		<Button variant="primary" icon="user-plus" onclick={() => (inviting = true)}>Undang pengguna</Button>
	{/snippet}
</PageHeader>

{#if errorMessage && !inviting}
	<div class="mb-4"><Banner tone="danger" title="Kendala">{errorMessage}</Banner></div>
{/if}
{#if notice}
	<div class="mb-4">
		<Banner tone="success" title="Berhasil">
			<p>{notice}</p>
			{#if activationLink}
				<div class="mt-3"><OneTimeLink url={activationLink} label="Link aktivasi" /></div>
			{/if}
		</Banner>
	</div>
{/if}

<Tabs
	tabs={[
		{ key: "", label: "Semua", count: people.length },
		{ key: "ACTIVE", label: "Pegawai aktif", count: activeCount },
		...(portalCount > 0
			? [{ key: "PORTAL", label: "Wali & siswa", count: portalCount }]
			: []),
		{ key: "INVITED", label: "Diundang", count: invitedCount },
	]}
	active={tab}
	onChange={(k) => {
		tab = k;
		shown = PAGE;
	}}
/>

<div class="mb-3 flex flex-wrap gap-2">
	<div class="relative min-w-60 flex-1">
		<Icon name="search" size={16} class="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-slate-400" />
		<input
			type="search"
			bind:value={search}
			placeholder="Cari nama, e-mail, atau NIK…"
			aria-label="Cari pengguna"
		 class={searchClass}
		/>
	</div>
	<label class="sr-only" for="u-role-filter">Filter peran</label>
	<select id="u-role-filter" bind:value={roleFilter} class="min-h-11 rounded-md border border-slate-300 bg-white px-3 text-sm">
		<option value="">Semua peran</option>
		{#each roleFilterOptions as r (r.code)}
			<option value={r.code}>{r.label}</option>
		{/each}
	</select>
</div>

<p class="mb-3 text-xs text-slate-500">
	Satu baris per orang dengan semua perannya. Peran seperti Guru atau Staf Tata Usaha
	diberikan dari layar modulnya; peran lain diatur di sini.
</p>

{#if loading}
	<p class="py-12 text-center text-sm text-slate-500">Memuat daftar pengguna…</p>
{:else if filteredPeople.length === 0}
	<EmptyState icon="users" title="Tidak ada pengguna" description="Tidak ada pengguna yang cocok dengan filter atau pencarian saat ini." />
{:else}
	<ul class="divide-y divide-slate-100 rounded-lg border border-slate-200 bg-white">
		{#each filteredPeople.slice(0, shown) as person (person.user_id)}
			<li class="flex flex-wrap items-center gap-3 px-3 py-3 sm:px-4">
				<PersonAvatar name={person.full_name} personId={person.person_id} size="sm" />
				<a href="/users/{person.user_id}" class="min-w-0 flex-1 basis-[calc(100%-3.5rem)] sm:basis-0">
					<span class="block truncate text-sm font-medium text-slate-900 hover:text-teal-800">
						{person.full_name}
					</span>
					<span class="block truncate text-xs text-slate-500">
						{person.email ?? "Tanpa e-mail"}
						{person.nik ? ` · NIK ${maskNik(person.nik)}` : ""}
					</span>
				</a>
				<span class="flex flex-wrap items-center gap-1 pl-11 sm:pl-0">
					{#each person.memberships as membership (membership.membership_id)}
						<span
							class="rounded-full bg-slate-100 px-2 py-0.5 text-xs font-medium text-slate-700"
							title={roleByCode(membership.role_code).description}
						>
							{roleLabel(membership.role_code)}
						</span>
					{/each}
				</span>
				{#if !person.person_id && !person.is_portal}
					<span class="rounded-full bg-amber-50 px-2 py-0.5 text-xs font-medium text-amber-800">Belum terhubung ke data orang</span>
				{/if}
				<StatusBadge value={person.is_active ? "ACTIVE" : "INVITED"} />
				{#if !person.is_active}
					<Button size="sm" variant="subtle" onclick={() => void handleResend(person)}>Kirim ulang</Button>
				{:else}
					<ActAsButton size="sm" accounts={person.memberships} name={person.full_name} />
				{/if}
			</li>
		{/each}
	</ul>
	{#if filteredPeople.length > shown}
		<div class="mt-3 text-center">
			<Button onclick={() => (shown += PAGE)}>Tampilkan {Math.min(PAGE, filteredPeople.length - shown)} lagi</Button>
			<p class="mt-1 text-xs text-slate-600">{shown} dari {filteredPeople.length} pengguna</p>
		</div>
	{/if}
{/if}

<Dialog
	open={inviting}
	title="Undang pengguna"
	description="Pengguna menerima tautan aktivasi sekali pakai yang berlaku 7 hari."
	onClose={() => (inviting = false)}
>
	{#if errorMessage}
		<div class="mb-3"><Banner tone="danger">{errorMessage}</Banner></div>
	{/if}
	<form id="invite-user-form" onsubmit={handleInvite} class="space-y-4">
		<label class="block text-sm">
			<span class="mb-1 block font-medium text-slate-800">NIK (16 digit) <span class="text-rose-600">*</span></span>
			<input
				type="text"
				inputmode="numeric"
				maxlength="16"
				bind:value={nik}
				onblur={() => void checkNik()}
				placeholder="16 digit angka sesuai KTP"
				required
				class={controlMonoClass}
			/>
			<span class="mt-1 block text-xs text-slate-500">
				{lookupHint ?? "NIK menghubungkan akun ke data pegawai/siswa/wali di seluruh modul."}
			</span>
		</label>

		<label class="block text-sm">
			<span class="mb-1 block font-medium text-slate-800">Nama lengkap <span class="text-rose-600">*</span></span>
			<input type="text" bind:value={fullName} required class={controlClass} />
		</label>

		<label class="block text-sm">
			<span class="mb-1 block font-medium text-slate-800">E-mail <span class="text-rose-600">*</span></span>
			<input type="email" bind:value={email} required placeholder="staf@lembaga.sch.id" class={controlClass} />
		</label>

		<label class="block text-sm">
			<span class="mb-1 block font-medium text-slate-800">Peran <span class="text-rose-600">*</span></span>
			<select bind:value={roleCode} required class={controlClass}>
				<option value="" disabled>Pilih peran</option>
				{#each roles as r (r.code)}
					<option value={r.code}>{r.label}</option>
				{/each}
			</select>
			{#if roleCode && roleByCode(roleCode).description}
				<span class="mt-1 block text-xs text-slate-500">{roleByCode(roleCode).description}</span>
			{/if}
		</label>

		<Banner tone="info">
			Peran seperti Guru atau Staf Tata Usaha diberikan dari layar modulnya, bukan dari sini.
		</Banner>
	</form>
	{#snippet footer()}
		<Button onclick={() => (inviting = false)}>Batal</Button>
		<Button
			variant="primary"
			icon="send"
			loading={submitting}
			onclick={() => (document.getElementById("invite-user-form") as HTMLFormElement | null)?.requestSubmit()}
		>
			Kirim undangan
		</Button>
	{/snippet}
</Dialog>
