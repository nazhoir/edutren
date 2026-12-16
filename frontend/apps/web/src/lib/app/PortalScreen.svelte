<script lang="ts">
	// Isi halaman portal: notifikasi, profil, atau tampilan modul nyata sesuai peta `portalRoutes.ts`.
	import { page } from "$app/state";
	import { roleByCode } from "../demo/core/permissions";
	import { moduleByCode } from "../demo/modules/registry";
	import EmptyState from "../demo/ui/EmptyState.svelte";
	import DynamicModuleView from "./DynamicModuleView.svelte";
	import LiveNotifications from "./LiveNotifications.svelte";
	import PortalList from "./PortalList.svelte";
	import { portalTarget } from "./portalRoutes";
	import { session } from "#lib";

	interface Props {
		/** Beranda area portal, dipakai untuk remah navigasi. */
		home: string;
	}

	const { home }: Props = $props();

	const path = $derived(page.url.pathname);
	const target = $derived(portalTarget(path));
	const moduleTarget = $derived(target?.kind === "module" ? target : null);
	const mod = $derived(moduleTarget ? moduleByCode(moduleTarget.code) : undefined);
	const userName = $derived(session.userName ?? "Pengguna");
	const workspace = $derived(session.activeContext?.workspace_name ?? "Ruang kerja Postren");
	const roleLabel = $derived(
		session.isSuperadmin && !session.activeContext
			? "Superadmin"
			: roleByCode(session.activeContext?.role_code ?? "STAFF").label,
	);
</script>

<svelte:head>
	<title>Portal | Postren</title>
</svelte:head>

{#if !target}
	<EmptyState
		title="Halaman belum tersedia"
		description="Menu ini belum memiliki tampilan di aplikasi. Silakan kembali ke beranda portal."
	/>
{:else if target.kind === "notifications"}
	<LiveNotifications {home} />
{:else if target.kind === "portal"}
	<PortalList endpoint={target.endpoint} title={target.title} description={target.description} {home} />
{:else if target.kind === "profile"}
	<div class="space-y-5">
		<header>
			<p class="text-xs font-semibold tracking-wide text-teal-700 uppercase">Profil</p>
			<h1 class="mt-0.5 text-2xl font-bold text-slate-900">{userName}</h1>
			<p class="mt-1 text-sm text-slate-600">Akun yang sedang aktif pada ruang kerja ini.</p>
		</header>
		<dl class="grid gap-3 rounded-xl border border-slate-200 bg-white p-5 text-sm sm:grid-cols-2">
			<div>
				<dt class="text-slate-500">Peran</dt>
				<dd class="font-medium text-slate-900">{roleLabel}</dd>
			</div>
			<div>
				<dt class="text-slate-500">Ruang kerja</dt>
				<dd class="font-medium text-slate-900">{workspace}</dd>
			</div>
		</dl>
	</div>
{:else if moduleTarget && mod}
	<DynamicModuleView code={moduleTarget.code} viewKey={moduleTarget.view} readonly portal {home} />
{:else}
	<EmptyState title="Modul tidak dikenal" description="Tampilan ini belum terdaftar pada katalog modul." />
{/if}
