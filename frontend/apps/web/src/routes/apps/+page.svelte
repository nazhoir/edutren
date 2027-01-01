<script lang="ts">
import {
	type AppCatalogItem,
	EdutrenApiError,
	type FoundationModuleOverview,
	type ModuleBundle,
	type ModuleGroup,
	type ModuleOperation,
	type ModuleOperationPreview,
} from "@edutren/api-client";
import { onMount } from "svelte";
import { session } from "#lib";
import { goto } from "$app/navigation";
import { page } from "$app/state";
import { CAPABILITY_OPTIONS } from "../../lib/app/settings/institutionCapabilities";
import { moduleAllowedInContext } from "../../lib/app/shell/liveNav";
// Module catalog of the real app.
import { gotoLogin } from "../../lib/app/shell/navigation";
import SetupSteps from "../../lib/app/settings/SetupSteps.svelte";
import { dateTimeShortId } from "../../lib/shared/core/format";
import { auditActionLabel, enumLabel } from "../../lib/shared/core/labels";
import {
	dependents,
	MODULES,
	moduleByCode,
	prerequisites,
	type RegisteredModule,
} from "../../lib/modules/registry";
import Banner from "../../lib/shared/ui/Banner.svelte";
import {
	RESTARTED,
	RESTART_SLOW,
	restartAndWait,
} from "../../lib/app/settings/restartService";
import Button from "../../lib/shared/ui/Button.svelte";
import Dialog from "../../lib/shared/ui/Dialog.svelte";
import EmptyState from "../../lib/shared/ui/EmptyState.svelte";
import { searchClass } from "../../lib/shared/ui/form/control";
import Icon from "../../lib/shared/ui/Icon.svelte";
import PageHeader from "../../lib/shared/ui/PageHeader.svelte";
import StatusBadge from "../../lib/shared/ui/StatusBadge.svelte";
import Tabs from "../../lib/shared/ui/Tabs.svelte";
import { stackTable } from "../../lib/shared/ui/stackTable";

let catalog = $state<AppCatalogItem[]>([]);
let loading = $state(true);
let errorMessage = $state<string | null>(null);
let actionNotice = $state<string | null>(null);
let tab = $state("all");
let q = $state("");
let busyCode = $state<string | null>(null);
let uninstallItem = $state<{ code: string; label: string } | null>(null);
let confirmItem = $state<{
	mod: RegisteredModule;
	enable: boolean;
	extra: string[];
} | null>(null);
let restartNeeded = $state(false);
let restartBusy = $state(false);
let binaryErrors = $state<string[]>([]);
let bundle = $state<ModuleBundle | null>(null);
let bundleBusy = $state(false);
let capabilities = $state<string[]>([]);
let capabilitiesBusy = $state(false);
// Module groups, previews, and operation history.
let groups = $state<ModuleGroup[]>([]);
let operations = $state<ModuleOperation[]>([]);
let foundationOverview = $state<FoundationModuleOverview | null>(null);
let groupBusy = $state<string | null>(null);
let preview = $state<ModuleOperationPreview | null>(null);
let previewBusy = $state(false);

const setupMode = $derived(page.url.searchParams.get("setup") === "1");
const institutionId = $derived(session.activeContext?.institution_id ?? null);
const canEditCapabilities = $derived(
	session.activeContext?.scope_type === "INSTITUTION" &&
		(session.isSuperadmin ||
			Boolean(session.activeContext?.role_code?.includes("ADMIN"))),
);
const enabledSet = $derived(
	new Set(
		catalog.length
			? catalog.filter((c) => c.is_enabled).map((c) => c.code)
			: session.enabledModules,
	),
);
const catalogByCode = $derived(
	new Map(catalog.map((item) => [item.code, item])),
);

// Server catalog modules unknown to the local screen registry (platform modules
// and `.pmod` packages): still shown and installable so the visible cards match
// the total catalog count.
const packageModules = $derived(
	catalog
		.filter((item) => !moduleByCode(item.code))
		.map(
			(item): RegisteredModule => ({
				code: item.code,
				label: item.name,
				icon: item.kind === "platform" ? "settings" : "box",
				description: item.summary,
				views: [],
				meta: {
					code: item.code,
					name: item.name,
					summary: item.summary,
					category: item.category,
					categoryRank: 99,
					tier: item.tier,
					dependsOn: item.depends_on,
					roles: [],
					prefixes: [],
					routeCount: 0,
					tables: [],
				},
				categoryLabel: item.kind === "platform" ? "Platform" : "Modul tambahan",
			}),
		),
);
const moduleName = (code: string) =>
	moduleByCode(code)?.label ?? catalogByCode.get(code)?.name ?? code;
/** The server names modules by their code: `academic: Modul 'academic' masih …`. */
const withModuleNames = (text: string) =>
	text
		.replace(/^'?[a-z_]+'?: /, "")
		.replace(/'([a-z_]+)'/g, (_, code: string) => moduleName(code));
const isPackage = (code: string) => !moduleByCode(code);
// Prerequisites: the local registry for built-in modules, the server catalog for packages.
const prerequisitesOf = (m: RegisteredModule) =>
	isPackage(m.code) ? m.meta.dependsOn : prerequisites(m.code);

const visibleModules = $derived.by(() => {
	const term = q.trim().toLowerCase();
	return [...MODULES, ...packageModules].filter((m) => {
		// The server catalog has already filtered out modules that do not apply to
		// this institution's category/type/capabilities.
		if (catalog.length && !catalogByCode.has(m.code)) return false;
		const on = enabledSet.has(m.code);
		if (tab === "on" && !on) return false;
		if (tab === "off" && on) return false;
		if (!term) return true;
		return `${m.label} ${m.description} ${m.code} ${m.categoryLabel}`
			.toLowerCase()
			.includes(term);
	});
});

function grouped(list: RegisteredModule[]) {
	const out: { title: string; items: RegisteredModule[] }[] = [];
	for (const m of list) {
		const title = `${m.meta.tier === "core" ? "Modul inti" : "Modul tambahan"} · ${m.categoryLabel}`;
		let g = out.find((x) => x.title === title);
		if (!g) {
			g = { title, items: [] };
			out.push(g);
		}
		g.items.push(m);
	}
	return out;
}

async function loadCatalog() {
	if (!session.hasSession()) {
		await gotoLogin();
		return;
	}
	loading = true;
	errorMessage = null;
	try {
		[catalog, bundle] = await Promise.all([
			session.client.listApps(),
			session.client.getModuleBundle().catch(() => null),
		]);
		[groups, operations] = await Promise.all([
			session.client.listModuleGroups().catch(() => []),
			session.client.listModuleOperations().catch(() => []),
		]);
		if (session.activeContext?.scope_type === "FOUNDATION") {
			foundationOverview = await session.client
				.getFoundationModuleOverview()
				.catch(() => null);
		} else {
			foundationOverview = null;
		}
		if (institutionId) {
			capabilities = await session.client
				.getInstitutionCapabilities(institutionId)
				.then((res) => res.capabilities)
				.catch(() => []);
		}
	} catch (err) {
		errorMessage =
			err instanceof EdutrenApiError
				? err.message
				: "Gagal memuat katalog modul.";
	} finally {
		loading = false;
	}
}

function askToggle(m: RegisteredModule) {
	const enable = !enabledSet.has(m.code);
	const extra = enable
		? prerequisitesOf(m).filter((d) => !enabledSet.has(d))
		: dependents(m.code).filter((d) => enabledSet.has(d));
	confirmItem = { mod: m, enable, extra };
}

/** Uninstall a module without data (F2.01). Modules with data are rejected by the server. */
async function applyUninstall() {
	if (!uninstallItem) return;
	const mod = uninstallItem;
	busyCode = mod.code;
	errorMessage = null;
	actionNotice = null;
	try {
		await session.client.uninstallApp(mod.code);
		actionNotice = `${mod.label} dicopot dari ruang kerja ini.`;
		uninstallItem = null;
		await loadCatalog();
		await session.hydrate();
	} catch (err) {
		uninstallItem = null;
		errorMessage =
			err instanceof EdutrenApiError ? err.message : "Gagal mencopot modul.";
	} finally {
		busyCode = null;
	}
}

async function applyToggle() {
	if (!confirmItem) return;
	const { mod, enable } = confirmItem;
	busyCode = mod.code;
	errorMessage = null;
	actionNotice = null;
	try {
		if (enable) {
			const res = await session.client.installApp(mod.code);
			actionNotice = `${mod.label} dipasang (${res.installed_modules.map(moduleName).join(", ")}).`;
			binaryErrors = res.binary_errors ?? [];
			restartNeeded = res.restart_required;
		} else {
			await session.client.disableApp(mod.code);
			actionNotice = `${mod.label} dinonaktifkan; data tetap tersimpan.`;
		}
		confirmItem = null;
		await loadCatalog();
		await session.hydrate();
	} catch (err) {
		confirmItem = null;
		errorMessage =
			err instanceof EdutrenApiError
				? err.message
				: "Gagal memperbarui status modul.";
	} finally {
		busyCode = null;
	}
}

// The institution's capabilities decide which modules are offered.
async function saveCapabilities() {
	if (!institutionId) return;
	capabilitiesBusy = true;
	errorMessage = null;
	actionNotice = null;
	try {
		const res = await session.client.updateInstitutionCapabilities(
			institutionId,
			capabilities,
		);
		capabilities = res.capabilities;
		actionNotice = "Layanan lembaga disimpan. Katalog menyesuaikan.";
		await loadCatalog();
	} catch (err) {
		errorMessage =
			err instanceof EdutrenApiError
				? err.message
				: "Gagal menyimpan layanan lembaga.";
	} finally {
		capabilitiesBusy = false;
	}
}

// Install the whole institution category package at once.
async function installSuggestedBundle() {
	bundleBusy = true;
	errorMessage = null;
	actionNotice = null;
	try {
		const res = await session.client.installModuleBundle();
		actionNotice = `Paket ${bundle?.label ?? res.bundle}: ${res.installed_modules.length} modul terpasang${
			res.skipped.length ? `, ${res.skipped.length} dilewati` : ""
		}.`;
		await loadCatalog();
		await session.hydrate();
	} catch (err) {
		errorMessage =
			err instanceof EdutrenApiError
				? err.message
				: "Gagal memasang paket modul.";
	} finally {
		bundleBusy = false;
	}
}

// Pratinjau (dry-run) sebelum memasang/mencopot grup.
async function previewGroup(group: ModuleGroup, install: boolean) {
	previewBusy = true;
	errorMessage = null;
	try {
		preview = await session.client.previewModuleOperation({
			action: install ? "INSTALL" : "DISABLE",
			group: group.code,
		});
	} catch (err) {
		errorMessage =
			err instanceof EdutrenApiError
				? err.message
				: "Gagal menyiapkan pratinjau.";
	} finally {
		previewBusy = false;
	}
}

// Install/uninstall all group members in one operation.
async function applyGroup(group: ModuleGroup, install: boolean) {
	groupBusy = group.code;
	errorMessage = null;
	actionNotice = null;
	try {
		const res = install
			? await session.client.installModuleGroup(group.code)
			: await session.client.disableModuleGroup(group.code);
		actionNotice = install
			? `Grup ${group.label}: ${res.installed_modules.length} modul terpasang.`
			: `Grup ${group.label}: ${res.disabled_modules.length} modul dicopot${
					res.skipped.length ? `, ${res.skipped.length} dilewati` : ""
				}.`;
		preview = null;
		await loadCatalog();
		await session.hydrate();
	} catch (err) {
		errorMessage =
			err instanceof EdutrenApiError
				? err.message
				: "Gagal memproses grup modul.";
	} finally {
		groupBusy = null;
	}
}

async function restartService() {
	restartBusy = true;
	errorMessage = null;
	try {
		const back = await restartAndWait(session.client);
		restartNeeded = false;
		if (back) {
			await loadCatalog();
			actionNotice = RESTARTED;
		} else errorMessage = RESTART_SLOW;
	} catch (err) {
		errorMessage =
			err instanceof EdutrenApiError
				? err.message
				: "Gagal memulai ulang layanan.";
	} finally {
		restartBusy = false;
	}
}

onMount(() => {
	void loadCatalog();
});
</script>

<svelte:head>
	<title>Katalog modul · Edutren</title>
</svelte:head>

<PageHeader
	title="Katalog modul"
	description="{enabledSet.size} dari {catalog.length || MODULES.length} modul aktif. Modul nonaktif tidak tampil di menu dan perannya tidak dapat diberikan."
	icon="box"
	crumbs={[{ label: "Admin", href: "/" }, { label: "Katalog modul" }]}
/>

{#if setupMode}
	<div class="mb-4">
		<SetupSteps current={3} skipHref="/domain?setup=1" skipLabel="Lewati tahap modul" />
		<Banner tone="info" title="Ruang kerja siap. Pilih modul yang ingin diaktifkan.">
			<p>Mulai dari modul inti (peserta didik, pegawai, akademik, tagihan, persetujuan) lalu tambahkan plugin sesuai kebutuhan lembaga.</p>
			<div class="mt-2">
				<Button size="sm" variant="primary" iconRight="arrow-right" href="/domain?setup=1">
					Lanjut: Atur domain aplikasi
				</Button>
			</div>
		</Banner>
	</div>
{/if}

{#if actionNotice}
	<div class="mb-4"><Banner tone="success">{actionNotice}</Banner></div>
{/if}

{#if restartNeeded}
	<div class="mb-4">
		<Banner tone="warning" title="Modul baru berjalan setelah layanan dimulai ulang">
			<p>Berkas modul sudah disiapkan. Edutren tidak bisa dibuka sekitar 10 detik, lalu halaman ini tersambung kembali sendiri.</p>
			{#if binaryErrors.length > 0}
				<ul class="mt-1 list-disc pl-5 text-xs">
					{#each binaryErrors as bErr (bErr)}
						<li>{bErr}</li>
					{/each}
				</ul>
			{/if}
			<div class="mt-2">
				<Button size="sm" variant="primary" loading={restartBusy} onclick={() => void restartService()}>
					Mulai ulang layanan
				</Button>
			</div>
		</Banner>
	</div>
{/if}

{#if errorMessage}
	<div class="mb-4">
		<Banner tone="danger" title="Terjadi kendala">
			<p>{errorMessage}</p>
			{#if catalog.length === 0}
				<p class="mt-1 text-xs">
					Daftar modul disembunyikan sampai katalog server berhasil dimuat, supaya tidak ada modul yang tampil
					seolah tersedia padahal belum bisa dipasang.
				</p>
			{/if}
			{#snippet actions()}
				<Button size="sm" variant="secondary" icon="refresh" onclick={() => void loadCatalog()}>Coba lagi</Button>
			{/snippet}
		</Banner>
	</div>
{/if}

{#if !session.activeContext && !loading}
	<EmptyState
		icon="building"
		title="Belum ada ruang kerja aktif"
		description="Buat atau pilih Yayasan/Lembaga terlebih dahulu sebelum memasang modul."
	>
		{#snippet children()}
			<Button variant="primary" href="/setup/workspace">Buka ruang kerja</Button>
		{/snippet}
	</EmptyState>
{:else if !loading && catalog.length === 0 && errorMessage}
	<EmptyState
		icon="alert"
		title="Katalog modul gagal dimuat"
		description={errorMessage}
	>
		{#snippet children()}
			<Button variant="primary" icon="refresh" onclick={() => void loadCatalog()}>Coba lagi</Button>
		{/snippet}
	</EmptyState>
{:else}
	<div class="mb-3 flex flex-wrap items-center gap-2">
		<div class="relative min-w-60 flex-1">
			<Icon name="search" size={16} class="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-slate-400" />
			<input
				type="search"
				bind:value={q}
				placeholder="Cari nama, kode, atau fungsi modul…"
				aria-label="Cari modul"
			 class={searchClass}
			/>
		</div>
	</div>

	{#if bundle && bundle.modules.some((code) => !enabledSet.has(code))}
		<div class="mb-3 flex flex-wrap items-center gap-3 rounded-lg border border-teal-200 bg-teal-50/60 p-3">
			<div class="min-w-0 flex-1">
				<p class="text-sm font-semibold text-slate-900">Paket disarankan: {bundle.label}</p>
				<p class="text-xs text-slate-600">
					Belum dipasang: {bundle.modules.filter((code) => !enabledSet.has(code)).map(moduleName).join(", ")}.
				</p>
			</div>
			<Button
				variant="secondary"
				size="sm"
				disabled={bundleBusy}
				onclick={() => void installSuggestedBundle()}
			>
				{bundleBusy ? "Memasang…" : "Pasang paket"}
			</Button>
		</div>
	{/if}

	{#if canEditCapabilities}
		<div class="mb-3 rounded-lg border border-slate-200 bg-white p-3">
			<p class="text-sm font-semibold text-slate-900">Layanan yang dijalankan lembaga</p>
			<p class="mb-2 text-xs text-slate-600">Menentukan modul yang ditawarkan, mis. asrama dan PKL. Perubahan langsung menyaring katalog.</p>
			<div class="grid gap-2 sm:grid-cols-2">
				{#each CAPABILITY_OPTIONS as c (c.value)}
					<label class="flex items-center gap-2 text-sm">
						<input type="checkbox" value={c.value} bind:group={capabilities} class="size-4 accent-teal-700" />
						{c.label}
					</label>
				{/each}
			</div>
			<div class="mt-2">
				<Button variant="secondary" size="sm" disabled={capabilitiesBusy} onclick={() => void saveCapabilities()}>
					{capabilitiesBusy ? "Menyimpan…" : "Simpan"}
				</Button>
			</div>
		</div>
	{/if}

	{#if groups.length}
		<div class="mb-3 rounded-lg border border-slate-200 bg-white p-3">
			<p class="text-sm font-semibold text-slate-900">Grup modul</p>
			<p class="mb-2 text-xs text-slate-600">
				Pasang atau copot beberapa modul sekaligus; seluruh anggota wajib dipasang dalam satu operasi.
			</p>
			<ul class="grid gap-2 sm:grid-cols-2">
				{#each groups as group (group.code)}
					{@const pending = group.members.filter((m) => !enabledSet.has(m.module_id)).length}
					<li class="rounded-md border border-slate-200 p-2">
						<div class="flex items-start justify-between gap-2">
							<div class="min-w-0">
								<p class="text-sm font-medium text-slate-900">{group.label}</p>
								<p class="text-xs text-slate-500">
									{group.kind === "SUITE" ? "Kelompok menu" : "Paket"} · {group.members.length} modul · {pending} belum
									dipasang
								</p>
							</div>
							<StatusBadge value={group.installed ? "INSTALLED" : "NOT_INSTALLED"} />
						</div>
						<div class="mt-2 flex flex-wrap gap-2">
							<Button
								size="sm"
								variant="secondary"
								disabled={previewBusy}
								onclick={() => void previewGroup(group, !group.installed)}
							>
								Pratinjau
							</Button>
							<Button
								size="sm"
								variant={group.installed ? "danger" : "primary"}
								loading={groupBusy === group.code}
								onclick={() => void applyGroup(group, !group.installed)}
							>
								{group.installed ? "Copot grup" : "Pasang grup"}
							</Button>
						</div>
					</li>
				{/each}
			</ul>
		</div>
	{/if}

	{#if operations.length}
		<details class="mb-3 rounded-lg border border-slate-200 bg-white p-3">
			<summary class="cursor-pointer text-sm font-semibold text-slate-900">
				Riwayat operasi modul ({operations.length})
			</summary>
			<ul class="mt-2 space-y-1 text-xs text-slate-600">
				{#each operations.slice(0, 10) as operation (operation.id)}
					<li>
						<span class="font-medium">{auditActionLabel(operation.action)}</span> · {enumLabel(operation.status)}
						{#if operation.module_id}· {operation.module_id}{/if}
						· {dateTimeShortId(operation.started_at)}
						{#if operation.skipped.length}· dilewati: {operation.skipped.length}{/if}
					</li>
				{/each}
			</ul>
		</details>
	{/if}

	<Tabs
		tabs={[
			{ key: "all", label: "Semua", count: catalog.length || MODULES.length },
			{ key: "on", label: "Terpasang", count: enabledSet.size },
			{ key: "off", label: "Belum dipasang", count: Math.max((catalog.length || MODULES.length) - enabledSet.size, 0) },
		]}
		active={tab}
		onChange={(k) => (tab = k)}
	/>

	{#if session.activeContext?.scope_type === "FOUNDATION"}
		<p class="mt-2 text-xs text-slate-500">
			Konteks Yayasan menampilkan modul skala yayasan (termasuk <strong>Kartu Identitas</strong>, <strong>Kartu Non-Tunai, Uang Saku &amp; Tabungan</strong>, serta <strong>modul SDM &amp; Presensi</strong> yang otomatis aktif di seluruh lembaga saat diaktifkan). Modul operasional khusus lembaga dipantau pada panel di bawah.
		</p>
		{#if foundationOverview && foundationOverview.institutions.length > 0}
			<details class="mt-3 rounded-lg border border-slate-200 bg-white p-3">
				<summary class="cursor-pointer text-sm font-semibold text-slate-900">
					Pemantauan modul lembaga ({foundationOverview.institutions.length} lembaga · {foundationOverview.modules.filter((m) => m.scope_only_institution).length} modul khusus lembaga)
				</summary>
				<p class="mt-1 text-xs text-slate-600">
					Pantau status aktif setiap modul di seluruh lembaga di bawah Yayasan Anda.
				</p>
				<div class="mt-3 overflow-x-auto">
					<table {@attach stackTable} class="w-full min-w-[560px] text-left text-xs">
						<thead>
							<tr class="border-b border-slate-200 text-slate-500">
								<th class="py-1.5 pr-3 font-medium">Modul</th>
								<th class="py-1.5 pr-3 font-medium">Cakupan</th>
								<th class="py-1.5 pr-3 font-medium">Aktif</th>
								<th class="py-1.5 font-medium">Lembaga</th>
							</tr>
						</thead>
						<tbody class="divide-y divide-slate-100">
							{#each foundationOverview.modules as fm (fm.code)}
								{@const activeSet = new Set(fm.active_institution_ids)}
								<tr>
									<td class="py-2 pr-3 font-medium text-slate-900">{fm.name}</td>
									<td class="py-2 pr-3 text-slate-600">
										{fm.scope_only_institution ? "Khusus lembaga" : "Yayasan & lembaga"}
									</td>
									<td class="py-2 pr-3 text-slate-700">
										{fm.active_institution_ids.length} / {foundationOverview.institutions.length}
									</td>
									<td class="py-2">
										<div class="flex flex-wrap gap-1">
											{#each foundationOverview.institutions as inst (inst.id)}
												<span class="rounded px-1.5 py-0.5 text-[11px] {activeSet.has(inst.id) ? 'bg-teal-50 text-teal-800 ring-1 ring-teal-200' : 'bg-slate-100 text-slate-500'}">
													{inst.code || inst.name}
												</span>
											{/each}
										</div>
									</td>
								</tr>
							{/each}
						</tbody>
					</table>
				</div>
			</details>
		{/if}
	{/if}

	{#if loading}
		<p class="py-12 text-center text-sm text-slate-500">Memuat katalog modul…</p>
	{:else if visibleModules.length === 0}
		<EmptyState icon="box" title="Modul tidak ditemukan" description="Tidak ada modul yang cocok dengan kata kunci atau tab saat ini." />
	{:else}
		{#each grouped(visibleModules) as g (g.title)}
			<h2 class="mt-5 mb-2 text-xs font-semibold tracking-wide text-slate-500 uppercase first:mt-0">{g.title}</h2>
			<ul class="grid gap-3 md:grid-cols-2 xl:grid-cols-3">
				{#each g.items as m (m.code)}
					{@const on = enabledSet.has(m.code)}
					{@const itemState = catalogByCode.get(m.code)?.state ?? (on ? "ACTIVE" : "NOT_INSTALLED")}
					{@const isDisabled = itemState === "INACTIVE"}
					{@const deps = prerequisitesOf(m)}
					{@const here = moduleAllowedInContext(m, session.activeContext?.institution_category, session.activeContext?.scope_type)}
					{@const fit = catalogByCode.get(m.code)?.fit}
					{@const unavailable = catalogByCode.get(m.code)?.unavailable_reason ?? null}
					<li class="flex flex-col rounded-lg border bg-white p-4 {on ? 'border-slate-200' : 'border-dashed border-slate-300'}">
						<div class="flex items-start gap-3">
							<span class="grid size-10 shrink-0 place-items-center rounded-lg {on ? 'bg-teal-50 text-teal-800' : 'bg-slate-100 text-slate-500'}">
								<Icon name={m.icon} size={19} />
							</span>
							<div class="min-w-0 flex-1">
								<p class="font-semibold text-slate-900">{m.label}</p>
								<p class="text-xs text-slate-500">
									{#if isPackage(m.code)}
										Paket tambahan · menu dari manifest
									{:else}
										{m.meta.tier === "core" ? "Inti" : "Tambahan"} · {m.views.filter((v) => !v.hidden).length} layar
									{/if}
								</p>
							</div>
							<div class="flex flex-col items-end gap-1">
								<StatusBadge
									value={on ? "INSTALLED" : isDisabled ? "INACTIVE" : "NOT_INSTALLED"}
									label={on ? "Terpasang" : isDisabled ? "Nonaktif" : "Belum dipasang"}
									tone={on ? "success" : isDisabled ? "warning" : "neutral"}
								/>
								{#if fit === "required"}
									<StatusBadge value="REQUIRED" tone="info" label="Wajib" />
								{:else if fit === "recommended"}
									<StatusBadge value="RECOMMENDED" tone="warning" label="Disarankan" />
								{/if}
							</div>
						</div>

						<p class="mt-2 flex-1 text-sm text-slate-600">{m.description}</p>
						{#if unavailable}
							<p class="mt-2 rounded-md border border-amber-200 bg-amber-50 px-2.5 py-1.5 text-xs text-amber-900">
								{unavailable}
							</p>
						{/if}

						{#if deps.length}
							<p class="mt-2 text-xs text-slate-500">
								Prasyarat: {deps.map((d) => `${moduleByCode(d)?.label ?? d}${enabledSet.has(d) ? " ✓" : ""}`).join(", ")}
							</p>
						{/if}
						{#if m.meta.roles.length}
							<p class="mt-1 text-xs text-slate-500">
								Peran: {m.meta.roles.map((r) => r.label).join(", ")}
							</p>
						{/if}
						{#if !here}
							<p class="mt-1 text-xs text-amber-800">
								Khusus {m.units?.map((unit) => enumLabel(unit)).join(", ")}.
							</p>
						{/if}

						<div class="mt-3 flex flex-wrap gap-2">
							{#if on && here && catalogByCode.get(m.code)?.kind !== "platform"}
								<Button size="sm" href="/modules/{m.code}">Buka</Button>
							{:else if on && catalogByCode.get(m.code)?.kind === "platform"}
								<span class="inline-flex items-center rounded-md bg-slate-100 px-2 py-1 text-xs text-slate-600">Layanan platform</span>
							{/if}
							{#if on}
								<Button
									size="sm"
									variant="danger"
									loading={busyCode === m.code}
									onclick={() => askToggle(m)}
								>
									Nonaktifkan
								</Button>
							{:else}
								<Button
									size="sm"
									variant="primary"
									loading={busyCode === m.code}
									reason={unavailable}
									onclick={() => askToggle(m)}
								>
									{isDisabled ? "Aktifkan" : "Pasang"}
								</Button>
								{#if isDisabled}
									<Button
										size="sm"
										variant="danger"
										loading={busyCode === m.code}
										onclick={() => (uninstallItem = m)}
									>
										Copot
									</Button>
								{/if}
							{/if}
						</div>
					</li>
				{/each}
			</ul>
		{/each}
	{/if}
{/if}

<Dialog
	open={!!confirmItem}
	title={confirmItem ? `${confirmItem.enable ? "Pasang" : "Nonaktifkan"} ${confirmItem.mod.label}?` : ""}
	size="sm"
	onClose={() => (confirmItem = null)}
>
	{#if confirmItem}
		{#if confirmItem.enable}
			<p class="text-sm text-slate-700">Menu, layar, dan peran milik modul ini akan langsung tersedia pada ruang kerja aktif.</p>
			{#if confirmItem.extra.length}
				<div class="mt-3">
					<Banner tone="info" title="Prasyarat ikut dipasang">
						{confirmItem.extra.map((d) => moduleByCode(d)?.label ?? d).join(", ")}
					</Banner>
				</div>
			{/if}
		{:else if confirmItem.extra.length}
			<Banner tone="danger" title="Tidak dapat dinonaktifkan">
				Masih dibutuhkan oleh modul aktif: {confirmItem.extra.map((d) => moduleByCode(d)?.label ?? d).join(", ")}.
			</Banner>
		{:else}
			<p class="text-sm text-slate-700">
				Menu dan peran modul disembunyikan dari ruang kerja ini. Seluruh data tetap tersimpan aman dan kembali saat dipasang ulang.
			</p>
		{/if}
	{/if}
	{#snippet footer()}
		<Button onclick={() => (confirmItem = null)}>Batal</Button>
		<Button
			variant={confirmItem?.enable ? "primary" : "danger"}
			reason={confirmItem && !confirmItem.enable && confirmItem.extra.length ? "Nonaktifkan modul yang bergantung terlebih dahulu." : null}
			loading={!!busyCode}
			onclick={() => void applyToggle()}
		>
			{confirmItem?.enable ? "Pasang" : "Nonaktifkan"}
		</Button>
	{/snippet}
</Dialog>

<Dialog
	open={!!uninstallItem}
	title={uninstallItem ? `Copot ${uninstallItem.label}?` : ""}
	size="sm"
	onClose={() => (uninstallItem = null)}
>
	<p class="text-sm text-slate-700">
		Modul dicopot hanya bila belum punya data. Modul yang sudah berisi data tidak dapat dicopot; gunakan Nonaktifkan untuk menyembunyikannya, atau arsipkan lalu hapus permanen data modul terlebih dahulu.
	</p>
	{#snippet footer()}
		<Button onclick={() => (uninstallItem = null)}>Batal</Button>
		<Button variant="danger" loading={!!busyCode} onclick={() => void applyUninstall()}>Copot</Button>
	{/snippet}
</Dialog>

<Dialog
	open={!!preview}
	title={preview ? `Pratinjau ${preview.action === "INSTALL" ? "pasang" : "copot"}` : ""}
	size="sm"
	onClose={() => (preview = null)}
>
	{#if preview}
		<p class="text-sm text-slate-700">
			{#if preview.steps.length}
				{preview.steps.length} modul akan {preview.action === "INSTALL" ? "dipasang" : "dicopot"}: {preview.steps.map(moduleName).join(", ")}.
			{:else}
				Tidak ada modul yang bisa {preview.action === "INSTALL" ? "dipasang" : "dicopot"} sekarang.
			{/if}
		</p>
		{#if preview.recommended.length}
			<p class="mt-2 text-xs text-slate-500">Disarankan juga: {preview.recommended.map(moduleName).join(", ")}.</p>
		{/if}
		{#if preview.blocked.length}
			<div class="mt-2">
				<Banner tone="warning" title="Sebagian tidak dapat dijalankan">
					<ul class="list-disc space-y-1 pl-4">
						{#each preview.blocked as reason (reason)}
							<li>{withModuleNames(reason)}</li>
						{/each}
					</ul>
				</Banner>
			</div>
		{/if}
	{/if}
	{#snippet footer()}
		<Button onclick={() => (preview = null)}>Tutup</Button>
	{/snippet}
</Dialog>
