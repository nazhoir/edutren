<script lang="ts">
import { onMount } from "svelte";
import { session } from "#lib";
import { goto } from "$app/navigation";
// Profil saya.
import ChangePasswordCard from "../../lib/app/ChangePasswordCard.svelte";
import GoogleAccountsCard from "../../lib/app/GoogleAccountsCard.svelte";
import { gotoLogin } from "../../lib/app/navigation";
import PersonDocumentsCard from "../../lib/app/PersonDocumentsCard.svelte";
import { scopeLabel } from "../../lib/app/terms";
import { maskNik } from "../../lib/shared/core/format";
import { roleByCode } from "../../lib/shared/core/permissions";
import Avatar from "../../lib/shared/ui/Avatar.svelte";
import Banner from "../../lib/shared/ui/Banner.svelte";
import Button from "../../lib/shared/ui/Button.svelte";
import { controlClass } from "../../lib/shared/ui/form/control";
import PageHeader from "../../lib/shared/ui/PageHeader.svelte";

let nik = $state<string | null>(null);
let personId = $state<string | null>(null);
let photoUrl = $state<string | null>(null);
let phone = $state("");
let contactSaved = $state(false);

const roleCode = $derived(
	session.activeContext?.role_code ??
		(session.isSuperadmin ? "FOUNDATION_ADMIN" : "STAFF"),
);
const role = $derived(roleByCode(roleCode));

onMount(async () => {
	if (!session.hasSession()) {
		await gotoLogin();
		return;
	}
	phone = session.userPhone ?? "";
	// When the admin has access to the user list, fetch the NIK and then resolve person_id for the personal files widget.
	try {
		const users = await session.client.listUsers();
		const mine = users.find(
			(u) =>
				u.user_id === session.userId ||
				(session.userEmail && u.email === session.userEmail),
		);
		if (mine?.nik) {
			nik = mine.nik;
			const person = await session.client
				.personLookupByNik(mine.nik)
				.catch(() => null);
			personId = person?.id ?? null;
		}
	} catch {
		// Non-admin roles do not read the user list; still show the active session profile.
	}
});

async function handleLogout() {
	// Wait for the server to delete the cookie; otherwise the `/login` guard sends us back home.
	await session.logout();
	await goto("/login");
}
</script>

<svelte:head>
	<title>Profil saya · Edutren</title>
</svelte:head>

<PageHeader title="Profil saya" crumbs={[{ label: "Beranda", href: "/" }, { label: "Profil" }]} icon="user" />

<div class="grid gap-4 lg:grid-cols-3">
	<section class="rounded-lg border border-slate-200 bg-white p-4">
		<div class="flex items-center gap-3">
			{#if photoUrl}
				<img src={photoUrl} alt={session.userName ?? "Profil"} width="48" height="48" class="size-12 rounded-full border border-slate-200 object-cover" />
			{:else}
				<Avatar name={session.userName ?? "Pengguna"} size="lg" />
			{/if}
			<div class="min-w-0">
				<p class="truncate font-semibold text-slate-900">{session.userName ?? "Pengguna"}</p>
				<p class="truncate text-xs text-slate-500">{role.label}</p>
				{#if session.userEmail}
					<p class="truncate text-xs text-slate-500">{session.userEmail}</p>
				{/if}
			</div>
		</div>

		<h2 class="mt-4 text-sm font-semibold text-slate-900">Data identitas &amp; penugasan</h2>
		<dl class="mt-2 space-y-1.5 text-sm">
			{#if nik}
				<div class="flex justify-between gap-2">
					<dt class="text-slate-500">NIK</dt>
					<dd class="font-mono text-slate-800">{maskNik(nik)}</dd>
				</div>
			{/if}
			<div class="flex justify-between gap-2">
				<dt class="text-slate-500">Ruang kerja aktif</dt>
				<dd class="text-right font-medium text-slate-800">{session.activeContext?.workspace_name ?? "-"}</dd>
			</div>
			<div class="flex justify-between gap-2">
				<dt class="text-slate-500">Jumlah penugasan</dt>
				<dd class="text-slate-800">{session.availableContexts.length} keanggotaan</dd>
			</div>
		</dl>
		<p class="mt-3 text-xs text-slate-500">
			Koreksi NIK, nama resmi, atau tanggal lahir diajukan ke admin karena data orang dipakai bersama lintas modul.
		</p>
	</section>

	<section class="rounded-lg border border-slate-200 bg-white p-4">
		<h2 class="text-sm font-semibold text-slate-900">Kontak</h2>
		<label class="mt-3 block text-sm">
			<span class="mb-1 block font-medium text-slate-800">Nomor HP</span>
			<input value={phone} inputmode="tel" readonly disabled class="{controlClass} bg-slate-50 text-slate-600" />
		</label>
		<p class="mt-2 text-xs text-slate-500">
			Perubahan nomor HP dikelola oleh admin ruang kerja agar data kontak tetap sinkron lintas modul.
		</p>

		<div class="mt-6 border-t border-slate-100 pt-4"><ChangePasswordCard /></div>

		<h2 class="mt-6 text-sm font-semibold text-slate-900">Sesi perangkat</h2>
		<p class="mt-1 text-sm text-slate-600">Token sesi disimpan aman pada cookie HttpOnly.</p>
		<div class="mt-3 flex flex-wrap gap-2">
			<Button variant="danger" icon="logout" onclick={handleLogout}>Keluar dari perangkat ini</Button>
		</div>
	</section>

	<section class="rounded-lg border border-slate-200 bg-white p-4">
		<h2 class="text-sm font-semibold text-slate-900">Penugasan lembaga</h2>
		<ul class="mt-3 divide-y divide-slate-100 text-sm">
			{#each session.availableContexts as ctx (ctx.id)}
				<li class="flex items-center justify-between gap-2 py-2.5">
					<div class="min-w-0">
						<p class="truncate font-medium text-slate-900">{ctx.workspace_name}</p>
						<p class="text-xs text-slate-500">{roleByCode(ctx.role_code).label} · {scopeLabel(ctx.scope_type)}</p>
					</div>
					{#if session.activeContext?.id === ctx.id}
						<span class="rounded-full bg-teal-50 px-2 py-0.5 text-xs font-medium text-teal-800">Aktif</span>
					{:else}
						<Button size="sm" onclick={() => void session.switchContext(ctx.id)}>Pilih</Button>
					{/if}
				</li>
			{:else}
				<li class="py-4 text-sm text-slate-500">Belum ada penugasan lembaga.</li>
			{/each}
		</ul>
	</section>
</div>

{#if session.enabledModules.includes("google_workspace")}
	{#key session.activeContext?.id}<div class="mt-4"><GoogleAccountsCard /></div>{/key}
{/if}

{#if personId}
	<div class="mt-4">
		<PersonDocumentsCard {personId} canVerify={session.isSuperadmin || roleCode.includes("ADMIN")} onPhotoChange={(url) => (photoUrl = url)} />
	</div>
{/if}
