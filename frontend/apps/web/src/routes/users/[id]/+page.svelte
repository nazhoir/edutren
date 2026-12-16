<script lang="ts">
	// Detail pengguna & berkas pribadi (Foto, KTP, KK, Akta Kelahiran, Ijazah) — selaras `/demo/admin/users/[id]`.
	import { page } from "$app/state";
	import { goto } from "$app/navigation";
	import { onMount } from "svelte";
	import { type ManagedUser, PostrenApiError, type RoleSpec } from "@postren/api-client";
	import PersonDocumentsCard from "../../../lib/app/PersonDocumentsCard.svelte";
	import { maskNik } from "../../../lib/demo/core/format";
	import { roleByCode } from "../../../lib/demo/core/permissions";
	import Avatar from "../../../lib/demo/ui/Avatar.svelte";
	import Banner from "../../../lib/demo/ui/Banner.svelte";
	import Button from "../../../lib/demo/ui/Button.svelte";
	import EmptyState from "../../../lib/demo/ui/EmptyState.svelte";
	import PageHeader from "../../../lib/demo/ui/PageHeader.svelte";
	import StatusBadge from "../../../lib/demo/ui/StatusBadge.svelte";
	import { session } from "#lib";

	const userId = $derived(page.params.id ?? "");

	let user = $state<ManagedUser | null>(null);
	let roles = $state<RoleSpec[]>([]);
	let personId = $state<string | null>(null);
	let birthPlace = $state<string | null>(null);
	let birthDate = $state<string | null>(null);
	let photoUrl = $state<string | null>(null);
	let loading = $state(true);
	let error = $state<string | null>(null);
	let notice = $state<string | null>(null);
	let activationLink = $state<string | null>(null);

	async function load() {
		if (!session.hasSession()) {
			await goto("/login");
			return;
		}
		loading = true;
		error = null;
		try {
			const [uList, rList] = await Promise.all([
				session.client.listUsers(),
				session.client.listRoles(),
			]);
			roles = rList;
			user = uList.find((u) => u.user_id === userId) ?? null;
			if (user?.nik) {
				const pRes = await fetch(`/api/v1/persons/lookup?nik=${encodeURIComponent(user.nik)}`, {
					credentials: "same-origin",
				});
				if (pRes.ok) {
					const pJson = await pRes.json();
					personId = pJson.data?.id ?? null;
					birthPlace = pJson.data?.birth_place ?? null;
					birthDate = pJson.data?.birth_date ?? null;
				}
			}
		} catch (err) {
			error = err instanceof PostrenApiError ? err.message : "Gagal memuat profil pengguna.";
		} finally {
			loading = false;
		}
	}

	async function changeRole(newRole: string) {
		if (!user) return;
		error = null;
		notice = null;
		try {
			await session.client.updateMembershipRole(user.membership_id, newRole);
			notice = `Peran diperbarui menjadi ${roleByCode(newRole).label}.`;
			await load();
		} catch (err) {
			error = err instanceof PostrenApiError ? err.message : "Gagal mengubah peran.";
		}
	}

	async function resendActivation() {
		if (!user) return;
		error = null;
		notice = null;
		try {
			const res = await session.client.reissueActivation(user.user_id);
			const origin = typeof window === "undefined" ? "" : window.location.origin;
			activationLink = `${origin}/activate?token=${encodeURIComponent(res.activation_token)}`;
			notice = "Tautan aktivasi baru diterbitkan (berlaku 7 hari).";
			await load();
		} catch (err) {
			error = err instanceof PostrenApiError ? err.message : "Gagal menerbitkan tautan aktivasi.";
		}
	}

	onMount(() => {
		void load();
	});
</script>

<svelte:head>
	<title>{user?.full_name ?? "Detail pengguna"} · Postren</title>
</svelte:head>

<PageHeader
	title={user?.full_name ?? "Detail pengguna"}
	description={user ? `${user.email ?? "Tanpa e-mail"} · ${roleByCode(user.role_code).label}` : ""}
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
			{#if activationLink}
				<code class="mt-2 block overflow-x-auto rounded bg-white px-3 py-2 font-mono text-xs">{activationLink}</code>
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
				{#if birthPlace || birthDate}
					<div class="flex justify-between gap-2">
						<dt class="text-slate-500">Kelahiran</dt>
						<dd class="text-right text-slate-800">{[birthPlace, birthDate].filter(Boolean).join(", ")}</dd>
					</div>
				{/if}
			</dl>
		</section>

		<section class="rounded-lg border border-slate-200 bg-white p-4 lg:col-span-2">
			<h2 class="text-sm font-semibold text-slate-900">Peran pada ruang kerja aktif</h2>
			<p class="mt-1 text-xs text-slate-500">{session.activeContext?.workspace_name}</p>
			<div class="mt-3 max-w-md">
				<label class="block text-sm">
					<span class="mb-1 block font-medium text-slate-800">Peran ditugaskan</span>
					<select
						value={user.role_code}
						onchange={(e) => void changeRole(e.currentTarget.value)}
						class="min-h-11 w-full rounded-md border border-slate-300 bg-white px-3 text-sm"
					>
						{#each roles as r (r.code)}
							<option value={r.code}>{r.label} ({r.code})</option>
						{/each}
					</select>
				</label>
				<p class="mt-2 text-xs text-slate-600">{roleByCode(user.role_code).description}</p>
			</div>
		</section>
	</div>

	{#if personId}
		<div class="mt-4">
			<PersonDocumentsCard {personId} canVerify={true} onPhotoChange={(url) => (photoUrl = url)} />
		</div>
	{/if}
{/if}
