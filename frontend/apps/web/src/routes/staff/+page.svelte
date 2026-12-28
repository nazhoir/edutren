<script lang="ts">
// An employee's own services, for everyone who is not a teacher (teachers have them in `/teacher`).
import { session } from "#lib";
import { staffServices } from "../../lib/app/shell/liveNav";
import { PORTAL_ROUTES } from "../../lib/app/shell/portalRoutes";
import { STAFF_HOME } from "../../lib/app/shell/routes";
import { homeCrumb } from "../../lib/app/shell/sessionNav";
import { EmptyState, Icon, PageHeader } from "../../lib/shared/ui/index";

const services = $derived(
	staffServices(STAFF_HOME, session.enabledModules).map((service) => {
		const target = PORTAL_ROUTES[service.href];
		return {
			...service,
			description: target?.kind === "portal" ? target.description : undefined,
		};
	}),
);
</script>

<svelte:head>
	<title>Kepegawaian saya · Edutren</title>
</svelte:head>

<PageHeader
	title="Kepegawaian saya"
	description="Catatan dan pengajuan milik Anda sendiri di {session.activeContext?.workspace_name ?? 'ruang kerja ini'}."
	icon="id-card"
	crumbs={[homeCrumb(), { label: "Kepegawaian saya" }]}
/>

{#if !session.hydrated}
	<p class="py-16 text-center text-sm text-slate-600">Memuat layanan…</p>
{:else if services.length === 0}
	<EmptyState
		icon="id-card"
		title="Belum ada layanan kepegawaian"
		description="Lembaga Anda belum mengaktifkan modul presensi, cuti, klaim, atau penggajian."
	/>
{:else}
	<ul class="grid gap-3 sm:grid-cols-2 xl:grid-cols-3">
		{#each services as service (service.href)}
			<li>
				<a
					href={service.href}
					class="group flex h-full items-start gap-3 rounded-lg border border-slate-200 bg-white p-4 transition-colors hover:border-teal-300"
				>
					<span class="grid size-10 shrink-0 place-items-center rounded-lg bg-teal-50 text-teal-800">
						<Icon name={service.icon} size={19} />
					</span>
					<span class="min-w-0">
						<span class="block text-sm font-semibold text-slate-900 group-hover:text-teal-800">{service.label}</span>
						<span class="mt-0.5 block text-xs text-slate-600">{service.description}</span>
					</span>
				</a>
			</li>
		{/each}
	</ul>
{/if}
