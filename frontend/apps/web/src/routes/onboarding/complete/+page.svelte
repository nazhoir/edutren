<script lang="ts">
import { session } from "#lib";
import { homeFor } from "../../../lib/app/shell/routes";
import SetupSteps from "../../../lib/app/settings/SetupSteps.svelte";
import Icon from "../../../lib/shared/ui/Icon.svelte";
import PageHeader from "../../../lib/shared/ui/PageHeader.svelte";

// The last step of the setup wizard (Phase 5): sends the user to their
// work area's home. Modules and domains can still be changed at any time.
const target = $derived(homeFor(session.workContext));
const workspaceName = $derived(
	session.activeContext?.workspace_name ?? "ruang kerja Anda",
);
</script>

<svelte:head>
	<title>Penyiapan selesai · Edutren</title>
</svelte:head>

<PageHeader
	title="Penyiapan selesai"
	description="Instans Edutren sudah siap dipakai."
	icon="check"
	crumbs={[{ label: "Admin", href: "/" }, { label: "Penyiapan selesai" }]}
/>

<SetupSteps current={5} />

<section class="max-w-3xl rounded-xl border border-slate-200 bg-white p-6">
	<div class="flex items-start gap-3">
		<span class="grid size-11 shrink-0 place-items-center rounded-lg bg-emerald-50 text-emerald-700">
			<Icon name="check" size={22} />
		</span>
		<div>
			<h1 class="text-lg font-semibold text-slate-900">Semua langkah dasar selesai</h1>
			<p class="mt-1 text-sm text-slate-600">
				<span class="font-medium text-slate-900">{workspaceName}</span> sudah memiliki admin instans,
				ruang kerja, dan pengaturan modul serta domain. Semua langkah masih dapat diubah kapan saja.
			</p>
		</div>
	</div>

	<dl class="mt-5 grid gap-3 text-sm sm:grid-cols-2">
		<div class="rounded-lg border border-slate-200 p-3">
			<dt class="text-xs text-slate-500">Modul aktif</dt>
			<dd class="mt-0.5 font-semibold text-slate-900">{session.enabledModules.length} modul</dd>
		</div>
		<div class="rounded-lg border border-slate-200 p-3">
			<dt class="text-xs text-slate-500">Ruang kerja aktif</dt>
			<dd class="mt-0.5 truncate font-semibold text-slate-900">{workspaceName}</dd>
		</div>
	</dl>

	<div class="mt-6 flex flex-wrap items-center gap-3">
		<a
			href={target}
			class="inline-flex min-h-11 items-center gap-2 rounded-md bg-teal-700 px-4 py-2 text-sm font-semibold text-white hover:bg-teal-800"
		>
			Buka beranda
			<Icon name="arrow-right" size={16} />
		</a>
		<a
			href="/server"
			class="inline-flex min-h-11 items-center rounded-md border border-slate-300 bg-white px-4 py-2 text-sm font-medium text-slate-700 hover:bg-slate-50"
		>
			Periksa kesiapan server
		</a>
		<a
			href="/apps"
			class="inline-flex min-h-11 items-center rounded-md px-4 py-2 text-sm font-medium text-slate-600 hover:bg-slate-100"
		>
			Katalog modul
		</a>
	</div>
</section>
