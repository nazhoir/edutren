<script lang="ts">
	// Pengguna & penugasan ruang kerja — selaras penuh dengan `/demo/admin/users` (`lib/demo/pages/admin/Users.svelte`).
	import { PostrenApiError, type ManagedUser, type RoleSpec } from "@postren/api-client";
	import { inviteUserSchema } from "@postren/schemas";
	import { maskNik } from "../../lib/demo/core/format";
	import { roleByCode } from "../../lib/demo/core/permissions";
	import Avatar from "../../lib/demo/ui/Avatar.svelte";
	import Banner from "../../lib/demo/ui/Banner.svelte";
	import Button from "../../lib/demo/ui/Button.svelte";
	import Dialog from "../../lib/demo/ui/Dialog.svelte";
	import EmptyState from "../../lib/demo/ui/EmptyState.svelte";
	import Icon from "../../lib/demo/ui/Icon.svelte";
	import PageHeader from "../../lib/demo/ui/PageHeader.svelte";
	import StatusBadge from "../../lib/demo/ui/StatusBadge.svelte";
	import Tabs from "../../lib/demo/ui/Tabs.svelte";
	import { session } from "#lib";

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
	let integrationToken = $state<string | null>(null);

	const activeCount = $derived(users.filter((u) => u.is_active).length);
	const invitedCount = $derived(users.filter((u) => !u.is_active).length);

	const filteredUsers = $derived.by(() => {
		const q = search.trim().toLowerCase();
		return users.filter((user) => {
			if (tab === "ACTIVE" && !user.is_active) return false;
			if (tab === "INVITED" && user.is_active) return false;
			if (roleFilter && user.role_code !== roleFilter) return false;
			if (!q) return true;
			return (
				user.full_name.toLowerCase().includes(q) ||
				(user.email ?? "").toLowerCase().includes(q) ||
				(user.nik ?? "").includes(q)
			);
		});
	});

	function describe(err: unknown): string {
		return err instanceof PostrenApiError ? err.message : "Gagal terhubung ke server.";
	}

	function roleOptions(current?: string): RoleSpec[] {
		if (current && !roles.some((role) => role.code === current)) {
			return [...roles, { code: current, label: `${current} (modul nonaktif)`, module: null }];
		}
		return roles;
	}

	async function load() {
		loading = true;
		errorMessage = null;
		try {
			const [rList, uList, cRes] = await Promise.all([
				session.client.listRoles(),
				session.client.listUsers(),
				fetch("/api/v1/roles/custom", { credentials: "same-origin" }).catch(() => null),
			]);
			let mergedRoles = [...rList];
			if (cRes?.ok) {
				const cJson = await cRes.json();
				const customs = (cJson.data ?? []) as { code: string; label: string }[];
				for (const cr of customs) {
					if (!mergedRoles.some((x) => x.code === cr.code)) {
						mergedRoles.push({ code: cr.code, label: `${cr.label} (kustom)`, module: null });
					}
				}
			}
			roles = mergedRoles;
			if (!roleCode || !roles.some((role) => role.code === roleCode)) {
				roleCode = roles[0]?.code ?? "";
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
			const res = await fetch(`/api/v1/persons/lookup?nik=${encodeURIComponent(trimmed)}`, {
				credentials: "same-origin",
			});
			if (res.ok) {
				const json = await res.json();
				if (json.data?.full_name) {
					fullName = json.data.full_name;
					lookupHint = `Data orang ditemukan: ${json.data.full_name}.`;
				}
			}
		} catch {
			// biarkan input manual bila NIK baru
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
			errorMessage = parsed.error.issues[0]?.message ?? "Periksa kembali isian undangan.";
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

	async function handleResend(user: ManagedUser) {
		errorMessage = null;
		notice = null;
		activationLink = null;
		try {
			const res = await session.client.reissueActivation(user.user_id);
			const origin = typeof window === "undefined" ? "" : window.location.origin;
			activationLink = `${origin}/activate?token=${encodeURIComponent(res.activation_token)}`;
			notice = `Tautan aktivasi baru untuk ${user.email ?? user.full_name}.`;
			await load();
		} catch (err) {
			errorMessage = describe(err);
		}
	}

	async function handleRole(user: ManagedUser, role: string) {
		errorMessage = null;
		notice = null;
		try {
			await session.client.updateMembershipRole(user.membership_id, role);
			notice = `Peran ${user.full_name} diperbarui menjadi ${roleByCode(role).label}.`;
			await load();
		} catch (err) {
			errorMessage = describe(err);
		}
	}

	async function handleIntegrationToken() {
		const foundationId = session.activeContext?.foundation_id;
		if (!foundationId) return;
		errorMessage = null;
		notice = null;
		try {
			const res = await session.client.createFoundationIntegrationToken(
				foundationId,
				typeof window === "undefined" ? undefined : window.location.origin,
			);
			integrationToken = res.token;
			notice = `Token integrasi Yayasan ${res.foundation_code} dibuat. Token sebelumnya tidak lagi berlaku.`;
		} catch (err) {
			errorMessage = describe(err);
		}
	}
</script>

<svelte:head>
	<title>Pengguna &amp; penugasan · Postren</title>
</svelte:head>

<PageHeader
	title="Pengguna & penugasan"
	description="Setiap akun terhubung ke satu NIK; pengguna dapat bertugas di beberapa lembaga dalam satu yayasan."
	icon="users"
	crumbs={[{ label: "Admin", href: "/" }, { label: "Pengguna" }]}
>
	{#snippet actions()}
		{#if session.activeContext?.scope_type === "FOUNDATION"}
			<Button icon="key" onclick={() => void handleIntegrationToken()}>Token integrasi</Button>
		{/if}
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
				<code class="mt-2 block overflow-x-auto rounded bg-white px-3 py-2 font-mono text-xs text-slate-900">{activationLink}</code>
			{/if}
			{#if integrationToken}
				<code class="mt-2 block overflow-x-auto rounded bg-white px-3 py-2 font-mono text-xs text-slate-900">{integrationToken}</code>
			{/if}
		</Banner>
	</div>
{/if}

<Tabs
	tabs={[
		{ key: "", label: "Semua", count: users.length },
		{ key: "ACTIVE", label: "Aktif", count: activeCount },
		{ key: "INVITED", label: "Diundang", count: invitedCount },
	]}
	active={tab}
	onChange={(k) => (tab = k)}
/>

<div class="mb-3 flex flex-wrap gap-2">
	<div class="relative min-w-60 flex-1">
		<Icon name="search" size={16} class="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-slate-400" />
		<input
			type="search"
			bind:value={search}
			placeholder="Cari nama, e-mail, atau NIK…"
			aria-label="Cari pengguna"
			class="min-h-11 w-full rounded-md border border-slate-300 bg-white py-2 pr-3 pl-9 text-sm"
		/>
	</div>
	<label class="sr-only" for="u-role-filter">Filter peran</label>
	<select id="u-role-filter" bind:value={roleFilter} class="min-h-11 rounded-md border border-slate-300 bg-white px-3 text-sm">
		<option value="">Semua peran</option>
		{#each roles as r (r.code)}
			<option value={r.code}>{r.label}</option>
		{/each}
	</select>
</div>

{#if loading}
	<p class="py-12 text-center text-sm text-slate-500">Memuat daftar pengguna…</p>
{:else if filteredUsers.length === 0}
	<EmptyState icon="users" title="Tidak ada pengguna" description="Tidak ada pengguna yang cocok dengan filter atau pencarian saat ini." />
{:else}
	<ul class="divide-y divide-slate-100 rounded-lg border border-slate-200 bg-white">
		{#each filteredUsers as user (user.membership_id)}
			<li class="flex flex-wrap items-center gap-3 px-3 py-3 sm:px-4">
				<Avatar name={user.full_name} size="sm" />
				<a href="/users/{user.user_id}" class="min-w-0 flex-1">
					<span class="block truncate text-sm font-medium text-slate-900 hover:text-teal-800">
						{user.full_name}
					</span>
					<span class="block truncate text-xs text-slate-500">
						{user.email ?? "Tanpa e-mail"} · {roleByCode(user.role_code).label}
						{user.nik ? ` · NIK ${maskNik(user.nik)}` : ""}
					</span>
				</a>
				<StatusBadge value={user.is_active ? "ACTIVE" : "INVITED"} />
				<label class="sr-only" for="role-{user.membership_id}">Peran {user.full_name}</label>
				<select
					id="role-{user.membership_id}"
					value={user.role_code}
					onchange={(e) => void handleRole(user, e.currentTarget.value)}
					class="min-h-9 rounded-md border border-slate-300 bg-white px-2.5 text-xs font-medium text-slate-800"
				>
					{#each roleOptions(user.role_code) as r (r.code)}
						<option value={r.code}>{r.label}</option>
					{/each}
				</select>
				{#if !user.is_active}
					<Button size="sm" variant="subtle" onclick={() => void handleResend(user)}>Kirim ulang</Button>
				{/if}
			</li>
		{/each}
	</ul>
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
				class="min-h-11 w-full rounded-md border border-slate-300 px-3 font-mono text-sm"
			/>
			<span class="mt-1 block text-xs text-slate-500">
				{lookupHint ?? "NIK menghubungkan akun ke data pegawai/siswa/wali di seluruh modul."}
			</span>
		</label>

		<label class="block text-sm">
			<span class="mb-1 block font-medium text-slate-800">Nama lengkap <span class="text-rose-600">*</span></span>
			<input type="text" bind:value={fullName} required class="min-h-11 w-full rounded-md border border-slate-300 px-3 text-sm" />
		</label>

		<label class="block text-sm">
			<span class="mb-1 block font-medium text-slate-800">E-mail <span class="text-rose-600">*</span></span>
			<input type="email" bind:value={email} required placeholder="staf@lembaga.sch.id" class="min-h-11 w-full rounded-md border border-slate-300 px-3 text-sm" />
		</label>

		<label class="block text-sm">
			<span class="mb-1 block font-medium text-slate-800">Peran <span class="text-rose-600">*</span></span>
			<select bind:value={roleCode} required class="min-h-11 w-full rounded-md border border-slate-300 bg-white px-3 text-sm">
				{#each roles as r (r.code)}
					<option value={r.code}>{r.label} ({r.code})</option>
				{/each}
			</select>
		</label>

		<Banner tone="info">
			{roles.length} peran tersedia mengikuti modul yang aktif pada ruang kerja ini.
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
