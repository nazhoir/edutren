<script lang="ts">
// Portal page content: notifications, profile, or a real module view per the `portalRoutes.ts` map.

import { session } from "#lib";
import { goto } from "$app/navigation";
import { page } from "$app/state";
import { roleByCode } from "../../shared/core/index";
import { moduleByCode } from "../../modules/index";
import { EmptyState } from "../../shared/ui/index";
import DynamicModuleView from "../data/DynamicModuleView.svelte";
import ExamRoom from "../../modules/web/exams/ExamRoom.svelte";
import MyStudyPlans from "../../modules/education/screens/academic/MyStudyPlans.svelte";
import MyExams from "../../modules/web/exams/MyExams.svelte";
import GoogleAccountsCard from "../../modules/services/google-workspace/GoogleAccountsCard.svelte";
import LiveNotifications from "../shell/LiveNotifications.svelte";
import ModuleGate from "../shell/ModuleGate.svelte";
import OwnPhoto from "../people/OwnPhoto.svelte";
import PortalList from "./PortalList.svelte";
import {
	canonicalPortalPath,
	portalTarget,
	requiredModule,
} from "../shell/portalRoutes";

interface Props {
	/** Portal area home, used for breadcrumbs. */
	home: string;
}

const { home }: Props = $props();

const path = $derived(page.url.pathname);
// Old Indonesian links are redirected to the standard segments without adding browser history.
$effect(() => {
	const canonical = canonicalPortalPath(path);
	if (canonical)
		void goto(`${canonical}${page.url.search}`, { replaceState: true });
});
const target = $derived(portalTarget(path));
const moduleTarget = $derived(target?.kind === "module" ? target : null);
// Portal services only open when their owning module is active (menus are filtered too).
const needed = $derived(requiredModule(target));
const mod = $derived(
	moduleTarget ? moduleByCode(moduleTarget.code) : undefined,
);
const userName = $derived(session.userName ?? "Pengguna");
const workspace = $derived(
	session.activeContext?.workspace_name ?? "Ruang kerja Edutren",
);
const roleLabel = $derived(
	session.isSuperadmin && !session.activeContext
		? "Superadmin"
		: roleByCode(session.activeContext?.role_code ?? "STAFF").label,
);
</script>

<svelte:head>
	<title>Portal | Edutren</title>
</svelte:head>

{#if !target}
	<EmptyState
		title="Halaman belum tersedia"
		description="Menu ini belum memiliki tampilan di aplikasi. Silakan kembali ke beranda portal."
	/>
{:else if target.kind === "notifications"}
	<LiveNotifications {home} />
{:else if target.kind === "study-plan"}
	<ModuleGate code={needed ?? []} portal><MyStudyPlans {home} /></ModuleGate>
{:else if target.kind === "exams"}
	<ModuleGate code="cbt" portal><MyExams {home} /></ModuleGate>
{:else if target.kind === "exam-room"}
	<ModuleGate code="cbt" portal>
		{#key target.session}<ExamRoom sessionId={target.session} {home} />{/key}
	</ModuleGate>
{:else if target.kind === "portal"}
	<ModuleGate code={needed ?? []} portal>
		<PortalList endpoint={target.endpoint} title={target.title} description={target.description} {home} />
	</ModuleGate>
{:else if target.kind === "profile"}
	<div class="space-y-5">
		<header>
			<p class="text-xs font-semibold tracking-wide text-teal-700 uppercase">Profil</p>
			<h1 class="mt-0.5 text-2xl font-bold text-slate-900">{userName}</h1>
			<p class="mt-1 text-sm text-slate-600">Akun yang sedang aktif pada ruang kerja ini.</p>
		</header>
		<section class="rounded-xl border border-slate-200 bg-white p-5" aria-label="Foto profil"><OwnPhoto /></section>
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
		{#if home !== "/guardian" && session.enabledModules.includes("google_workspace")}<GoogleAccountsCard />{/if}
	</div>
{:else if moduleTarget && mod}
	<ModuleGate code={moduleTarget.code} portal>
		<DynamicModuleView code={moduleTarget.code} viewKey={moduleTarget.view} query={moduleTarget.query} readonly portal {home} />
	</ModuleGate>
{:else}
	<EmptyState title="Modul tidak dikenal" description="Tampilan ini belum terdaftar pada katalog modul." />
{/if}
