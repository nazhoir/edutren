<script lang="ts">
	// Peran & izin aplikasi nyata — selaras penuh 5 tab `/demo/admin/roles` (`lib/demo/pages/admin/Roles.svelte`):
	// 1. Peran (kartu tugas, batas, dan modul)
	// 2. Peran kustom (`/api/v1/roles/custom`)
	// 3. Matriks izin
	// 4. Akses fitur per peran (`/api/v1/roles/{code}/features`)
	// 5. Persetujuan CRUD berjenjang (`/api/v1/approval-policies`)
	import { onMount } from "svelte";
	import { goto } from "$app/navigation";
	import {
		ALL_PERMISSIONS,
		featureKey,
		PERMISSION_LABELS,
		ROLES,
		roleByCode,
	} from "../../lib/demo/core/permissions";
	import type { Permission } from "../../lib/demo/core/types";
	import { MODULES, moduleByCode } from "../../lib/demo/modules/registry";
	import Banner from "../../lib/demo/ui/Banner.svelte";
	import Button from "../../lib/demo/ui/Button.svelte";
	import Dialog from "../../lib/demo/ui/Dialog.svelte";
	import EmptyState from "../../lib/demo/ui/EmptyState.svelte";
	import Icon from "../../lib/demo/ui/Icon.svelte";
	import PageHeader from "../../lib/demo/ui/PageHeader.svelte";
	import Tabs from "../../lib/demo/ui/Tabs.svelte";
	import { session } from "#lib";

	type CustomRole = {
		id: string;
		code: string;
		label: string;
		description: string | null;
		permissions: string[];
	};
	type FeatureGrantDto = {
		feature_key: string;
		can_view: boolean;
		can_create: boolean;
		can_edit: boolean;
		can_delete: boolean;
	};
	type ApprovalPolicy = {
		id: string;
		feature_key: string;
		actions: string[];
		approver_roles: string[];
		is_active: boolean;
	};

	const GROUPS: { label: string; items: Permission[] }[] = [
		{ label: "Sistem & persetujuan", items: ["MANAGE", "APPROVE"] },
		{ label: "Keuangan", items: ["FINANCE_READ", "FINANCE_WRITE"] },
		{ label: "Toko & sarana prasarana", items: ["STORE_SELL", "STORE_MANAGE", "ASSET_MANAGE"] },
		{ label: "SDM & persuratan", items: ["HR_READ", "HR_WRITE", "LETTER_PROCESS"] },
		{ label: "Akademik", items: ["ACADEMIC_READ", "ACADEMIC_WRITE"] },
		{ label: "Konseling", items: ["COUNSELING_READ", "COUNSELING_WRITE"] },
		{ label: "Konten & portal", items: ["CONTENT_PUBLISH", "PORTAL_SELF", "SELF_SERVICE"] },
	];

	let tab = $state("peran");
	let showInactive = $state(false);
	let loading = $state(true);
	let saving = $state(false);
	let error = $state<string | null>(null);
	let notice = $state<string | null>(null);

	let customRoles = $state<CustomRole[]>([]);
	let policies = $state<ApprovalPolicy[]>([]);

	// Dialog peran kustom
	let roleDialog = $state(false);
	let newLabel = $state("");
	let newCode = $state("");
	let newDesc = $state("");
	let selectedPerms = $state<string[]>(["ACADEMIC_READ"]);

	// Tab akses fitur
	let accessRoleCode = $state("INSTITUTION_ADMIN");
	let accessQuery = $state("");
	let grantsMap = $state<Record<string, FeatureGrantDto>>({});
	let loadingGrants = $state(false);

	// Dialog kebijakan persetujuan CRUD
	let policyDialog = $state(false);
	let polFeature = $state("*");
	let polActions = $state<string[]>(["create", "edit", "delete"]);
	let polSteps = $state<string[]>(["PRINCIPAL"]);

	const canManage = $derived(session.isSuperadmin || Boolean(session.activeContext?.role_code?.includes("ADMIN")));
	const enabledSet = $derived(new Set(session.enabledModules));

	const visibleBuiltinRoles = $derived(
		canManage
			? ROLES.filter((r) => showInactive || r.module === null || enabledSet.has(r.module))
			: [roleByCode(session.activeContext?.role_code ?? "STAFF")],
	);

	const allCombinedRoles = $derived([
		...ROLES.map((r) => ({ code: r.code, label: r.label, grants: r.grants as string[], area: r.area, custom: false })),
		...customRoles.map((c) => ({ code: c.code, label: c.label, grants: c.permissions, area: "admin", custom: true })),
	]);

	const adminApproverRoles = $derived(allCombinedRoles.filter((r) => r.area === "admin"));

	const features = MODULES.flatMap((m) =>
		m.views
			.filter((v) => !v.hidden)
			.map((v) => ({
				module: m.label,
				moduleCode: m.code,
				view: v,
				key: featureKey(v),
				label: `${m.label} · ${v.label}`,
			})),
	);

	const shownFeatures = $derived(
		features.filter((f) => !accessQuery.trim() || f.label.toLowerCase().includes(accessQuery.trim().toLowerCase())),
	);

	const policyFeatures = [
		{ key: "*", label: "Semua fitur (kebijakan dasar)" },
		...features.map((f) => ({ key: f.key, label: f.label })),
	];

	function featureLabel(key: string): string {
		if (key === "*") return "Semua fitur (kebijakan dasar)";
		return features.find((f) => f.key === key)?.label ?? key;
	}

	function slugify(label: string): string {
		return label
			.normalize("NFKD")
			.replace(/[^A-Za-z0-9]+/g, "_")
			.replace(/^_+|_+$/g, "")
			.toUpperCase()
			.slice(0, 40);
	}

	async function api<T>(url: string, init?: RequestInit): Promise<T> {
		const res = await fetch(url, {
			credentials: "same-origin",
			headers: { "content-type": "application/json", ...(init?.headers ?? {}) },
			...init,
		});
		const json = await res.json().catch(() => ({}));
		if (!res.ok) {
			throw new Error(json?.error?.message ?? `Permintaan gagal (${res.status})`);
		}
		return (json.data ?? json) as T;
	}

	async function load() {
		if (!session.hasSession()) {
			await goto("/login");
			return;
		}
		loading = true;
		error = null;
		try {
			if (canManage) {
				const [c, p] = await Promise.all([
					api<CustomRole[]>("/api/v1/roles/custom"),
					api<ApprovalPolicy[]>("/api/v1/approval-policies"),
				]);
				customRoles = c;
				policies = p;
			}
		} catch (e) {
			error = e instanceof Error ? e.message : "Gagal memuat data peran.";
		} finally {
			loading = false;
		}
	}

	async function loadFeatureGrants(code: string) {
		if (!canManage || !code) return;
		loadingGrants = true;
		try {
			const list = await api<FeatureGrantDto[]>(`/api/v1/roles/${encodeURIComponent(code)}/features`);
			const map: Record<string, FeatureGrantDto> = {};
			for (const g of list) map[g.feature_key] = g;
			grantsMap = map;
		} catch {
			grantsMap = {};
		} finally {
			loadingGrants = false;
		}
	}

	function defaultGrantFor(roleCode: string, fKey: string, readonly?: boolean): FeatureGrantDto {
		const existing = grantsMap[fKey];
		if (existing) return existing;
		const role = allCombinedRoles.find((r) => r.code === roleCode);
		const isFull = role?.grants.includes("MANAGE") ?? false;
		const canRead = isFull || (role?.grants.length ?? 0) > 0;
		const canWrite = !readonly && (isFull || Boolean(role?.grants.some((g) => g.endsWith("_WRITE") || g.endsWith("_MANAGE") || g === "LETTER_PROCESS" || g === "STORE_SELL")));
		return {
			feature_key: fKey,
			can_view: canRead,
			can_create: canWrite,
			can_edit: canWrite,
			can_delete: isFull,
		};
	}

	function toggleFeatureGrant(fKey: string, readonly: boolean | undefined, field: "can_view" | "can_create" | "can_edit" | "can_delete") {
		const cur = defaultGrantFor(accessRoleCode, fKey, readonly);
		grantsMap = {
			...grantsMap,
			[fKey]: { ...cur, [field]: !cur[field] },
		};
	}

	async function saveFeatureGrants() {
		saving = true;
		error = null;
		notice = null;
		try {
			const grants = Object.values(grantsMap);
			await api(`/api/v1/roles/${encodeURIComponent(accessRoleCode)}/features`, {
				method: "PUT",
				body: JSON.stringify({ grants }),
			});
			notice = `Hak akses fitur untuk peran ${accessRoleCode} berhasil disimpan.`;
			await loadFeatureGrants(accessRoleCode);
		} catch (e) {
			error = e instanceof Error ? e.message : "Gagal menyimpan akses fitur.";
		} finally {
			saving = false;
		}
	}

	async function createCustomRole(e: SubmitEvent) {
		e.preventDefault();
		saving = true;
		error = null;
		notice = null;
		try {
			const code = (newCode.trim() || slugify(newLabel)).toUpperCase();
			await api("/api/v1/roles/custom", {
				method: "POST",
				body: JSON.stringify({
					code,
					label: newLabel.trim(),
					description: newDesc.trim() || null,
					permissions: selectedPerms,
				}),
			});
			newLabel = "";
			newCode = "";
			newDesc = "";
			selectedPerms = ["ACADEMIC_READ"];
			roleDialog = false;
			notice = "Peran kustom berhasil ditambahkan.";
			await load();
		} catch (err) {
			error = err instanceof Error ? err.message : "Gagal menyimpan peran kustom.";
		} finally {
			saving = false;
		}
	}

	async function removeCustomRole(id: string) {
		error = null;
		notice = null;
		try {
			await api(`/api/v1/roles/custom/${id}`, { method: "DELETE" });
			notice = "Peran kustom dihapus.";
			await load();
		} catch (err) {
			error = err instanceof Error ? err.message : "Gagal menghapus peran kustom.";
		}
	}

	function openPolicyModal(existing?: ApprovalPolicy) {
		if (existing) {
			polFeature = existing.feature_key;
			polActions = [...existing.actions];
			polSteps = [...existing.approver_roles];
		} else {
			polFeature = "*";
			polActions = ["create", "edit", "delete"];
			polSteps = ["PRINCIPAL"];
		}
		policyDialog = true;
	}

	async function savePolicy(e: SubmitEvent) {
		e.preventDefault();
		if (polActions.length === 0) {
			error = "Pilih minimal satu aksi CRUD.";
			return;
		}
		const steps = polSteps.filter(Boolean);
		if (steps.length === 0) {
			error = "Tambahkan minimal satu peran penyetuju.";
			return;
		}
		saving = true;
		error = null;
		notice = null;
		try {
			await api("/api/v1/approval-policies", {
				method: "POST",
				body: JSON.stringify({
					feature_key: polFeature,
					actions: polActions,
					approver_roles: steps,
					is_active: true,
				}),
			});
			policyDialog = false;
			notice = "Kebijakan persetujuan CRUD berjenjang tersimpan.";
			await load();
		} catch (err) {
			error = err instanceof Error ? err.message : "Gagal menyimpan kebijakan persetujuan.";
		} finally {
			saving = false;
		}
	}

	async function removePolicy(id: string) {
		error = null;
		notice = null;
		try {
			await api(`/api/v1/approval-policies/${id}`, { method: "DELETE" });
			notice = "Kebijakan persetujuan dihapus.";
			await load();
		} catch (err) {
			error = err instanceof Error ? err.message : "Gagal menghapus kebijakan.";
		}
	}

	$effect(() => {
		if (tab === "akses" && canManage) {
			void loadFeatureGrants(accessRoleCode);
		}
	});

	onMount(() => {
		void load();
	});
</script>

<svelte:head>
	<title>Peran &amp; izin · Edutren</title>
</svelte:head>

<PageHeader
	title={canManage ? "Peran & izin" : "Peran saya"}
	description={canManage
		? "Atur peran bawaan, peran kustom lembaga, matriks izin, akses lihat/tambah/ubah/hapus per fitur, dan persetujuan CRUD berjenjang."
		: "Rincian wewenang dan batasan pada peran Anda saat ini."}
	icon="shield"
	crumbs={[{ label: "Admin", href: "/" }, { label: canManage ? "Peran & izin" : "Peran saya" }]}
>
	{#snippet actions()}
		{#if canManage && tab === "kustom"}
			<Button variant="primary" icon="plus" onclick={() => (roleDialog = true)}>Buat peran kustom</Button>
		{:else if canManage && tab === "persetujuan"}
			<Button variant="primary" icon="plus" onclick={() => openPolicyModal()}>Tambah kebijakan</Button>
		{:else if canManage && tab === "akses"}
			<Button variant="primary" icon="check" loading={saving} onclick={() => void saveFeatureGrants()}>
				Simpan akses fitur
			</Button>
		{/if}
	{/snippet}
</PageHeader>

{#if notice}
	<div class="mb-4"><Banner tone="success">{notice}</Banner></div>
{/if}
{#if error}
	<div class="mb-4"><Banner tone="danger">{error}</Banner></div>
{/if}

{#if canManage}
	<Tabs
		tabs={[
			{ key: "peran", label: "Peran", count: visibleBuiltinRoles.length },
			{ key: "kustom", label: "Peran kustom", count: customRoles.length },
			{ key: "matriks", label: "Matriks izin", count: ALL_PERMISSIONS.length },
			{ key: "akses", label: "Akses fitur", count: features.length },
			{ key: "persetujuan", label: "Persetujuan CRUD", count: policies.length },
		]}
		active={tab}
		onChange={(k) => (tab = k)}
	/>
{/if}

{#if loading}
	<p class="py-12 text-center text-sm text-slate-500">Memuat peran &amp; kebijakan…</p>
{:else if tab === "peran"}
	{#if canManage}
		<div class="mb-3 flex items-center justify-end">
			<label class="flex items-center gap-2 text-xs text-slate-600">
				<input type="checkbox" bind:checked={showInactive} class="size-4 accent-teal-700" />
				Tampilkan juga peran dari modul yang belum dipasang
			</label>
		</div>
	{/if}
	<ul class="grid gap-3 md:grid-cols-2 xl:grid-cols-3">
		{#each visibleBuiltinRoles as r (r.code)}
			<li class="flex flex-col rounded-lg border border-slate-200 bg-white p-4">
				<div class="flex items-start justify-between gap-2">
					<div>
						<h2 class="font-semibold text-slate-900">{r.label}</h2>
						<p class="font-mono text-xs text-slate-500">{r.code}</p>
					</div>
					<span class="rounded bg-slate-100 px-2 py-0.5 text-xs text-slate-700">
						{r.module ? (moduleByCode(r.module)?.label ?? r.module) : "Inti"}
					</span>
				</div>
				<p class="mt-2 text-sm text-slate-600">{r.description}</p>
				{#if r.duties?.length}
					<ul class="mt-3 space-y-1 text-xs text-slate-700">
						{#each r.duties as d (d)}
							<li class="flex gap-1.5"><Icon name="check" size={14} class="mt-0.5 shrink-0 text-emerald-600" />{d}</li>
						{/each}
					</ul>
				{/if}
				{#if r.limits?.length}
					<ul class="mt-2 space-y-1 text-xs text-slate-500">
						{#each r.limits as lim (lim)}
							<li class="flex gap-1.5"><Icon name="lock" size={14} class="mt-0.5 shrink-0 text-slate-400" />{lim}</li>
						{/each}
					</ul>
				{/if}
				<div class="mt-3 flex flex-wrap gap-1 border-t border-slate-100 pt-2.5">
					{#each r.grants as g (g)}
						<span class="rounded bg-teal-50 px-1.5 py-0.5 text-[11px] font-medium text-teal-900">
							{PERMISSION_LABELS[g] ?? g}
						</span>
					{/each}
				</div>
			</li>
		{/each}
	</ul>
{:else if tab === "kustom"}
	{#if customRoles.length === 0}
		<EmptyState
			icon="shield"
			title="Belum ada peran kustom"
			description="Buat peran khusus seperti Wakil Kepala Kesiswaan atau Koordinator Tahfidz dengan kombinasi izin sendiri."
		>
			{#snippet children()}
				<Button variant="primary" icon="plus" onclick={() => (roleDialog = true)}>Buat peran kustom</Button>
			{/snippet}
		</EmptyState>
	{:else}
		<ul class="grid gap-3 md:grid-cols-2">
			{#each customRoles as r (r.id)}
				<li class="rounded-lg border border-slate-200 bg-white p-4">
					<div class="flex items-start justify-between gap-2">
						<div>
							<div class="flex items-center gap-2">
								<h2 class="font-semibold text-slate-900">{r.label}</h2>
								<span class="rounded bg-teal-50 px-1.5 py-0.5 text-[11px] font-medium text-teal-800">Peran kustom</span>
							</div>
							<p class="font-mono text-xs text-slate-500">{r.code}</p>
						</div>
						<Button size="sm" variant="danger" icon="trash" onclick={() => void removeCustomRole(r.id)}>Hapus</Button>
					</div>
					{#if r.description}
						<p class="mt-2 text-sm text-slate-600">{r.description}</p>
					{/if}
					<div class="mt-3 flex flex-wrap gap-1">
						{#each r.permissions as perm (perm)}
							<span class="rounded bg-slate-100 px-2 py-0.5 text-xs text-slate-700">
								{PERMISSION_LABELS[perm as Permission] ?? perm}
							</span>
						{/each}
					</div>
				</li>
			{/each}
		</ul>
	{/if}
{:else if tab === "matriks"}
	<div class="overflow-x-auto rounded-lg border border-slate-200 bg-white">
		<table class="min-w-full text-xs">
			<thead class="bg-slate-50 text-left font-semibold text-slate-700">
				<tr>
					<th class="sticky left-0 bg-slate-50 px-3 py-2.5">Izin</th>
					{#each allCombinedRoles.filter((r) => r.area === "admin") as r (r.code)}
						<th class="px-2.5 py-2.5 text-center whitespace-nowrap" title={r.code}>{r.label}</th>
					{/each}
				</tr>
			</thead>
			<tbody class="divide-y divide-slate-100">
				{#each GROUPS as g (g.label)}
					<tr class="bg-slate-50/70">
						<td colspan={allCombinedRoles.filter((r) => r.area === "admin").length + 1} class="px-3 py-1.5 font-semibold text-slate-600">
							{g.label}
						</td>
					</tr>
					{#each g.items as perm (perm)}
						<tr>
							<td class="sticky left-0 bg-white px-3 py-2 font-medium text-slate-800 whitespace-nowrap">
								{PERMISSION_LABELS[perm] ?? perm}
								<span class="block font-mono text-[10px] font-normal text-slate-400">{perm}</span>
							</td>
							{#each allCombinedRoles.filter((r) => r.area === "admin") as r (r.code)}
								<td class="px-2.5 py-2 text-center">
									{#if r.grants.includes(perm)}
										<span class="inline-grid size-5 place-items-center rounded-full bg-teal-50 text-teal-800" aria-label="Diizinkan">
											<Icon name="check" size={13} />
										</span>
									{:else}
										<span class="text-slate-300">-</span>
									{/if}
								</td>
							{/each}
						</tr>
					{/each}
				{/each}
			</tbody>
		</table>
	</div>
{:else if tab === "akses"}
	<div class="mb-3 flex flex-wrap items-center gap-2">
		<label class="text-sm font-medium text-slate-700" for="access-role">Peran:</label>
		<select id="access-role" bind:value={accessRoleCode} class="min-h-10 rounded-md border border-slate-300 bg-white px-3 text-sm font-medium">
			{#each allCombinedRoles as r (r.code)}
				<option value={r.code}>{r.label} ({r.code})</option>
			{/each}
		</select>
		<div class="relative min-w-60 flex-1">
			<Icon name="search" size={16} class="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-slate-400" />
			<input
				type="search"
				bind:value={accessQuery}
				placeholder="Saring modul atau nama layar…"
				aria-label="Saring fitur"
				class="min-h-10 w-full rounded-md border border-slate-300 bg-white py-1.5 pr-3 pl-9 text-sm"
			/>
		</div>
	</div>

	{#if loadingGrants}
		<p class="py-10 text-center text-sm text-slate-500">Memuat pengaturan fitur…</p>
	{:else}
		<div class="overflow-x-auto rounded-lg border border-slate-200 bg-white">
			<table class="min-w-full text-sm">
				<thead class="bg-slate-50 text-left text-xs font-semibold text-slate-600 uppercase">
					<tr>
						<th class="px-3 py-2.5">Modul &amp; Layar</th>
						<th class="px-3 py-2.5 text-center">Lihat</th>
						<th class="px-3 py-2.5 text-center">Tambah</th>
						<th class="px-3 py-2.5 text-center">Ubah</th>
						<th class="px-3 py-2.5 text-center">Hapus</th>
					</tr>
				</thead>
				<tbody class="divide-y divide-slate-100">
					{#each shownFeatures as f (f.key)}
						{@const g = defaultGrantFor(accessRoleCode, f.key, f.view.readonly)}
						<tr class="hover:bg-slate-50/70">
							<td class="px-3 py-2">
								<span class="font-medium text-slate-900">{f.label}</span>
								<span class="ml-1.5 font-mono text-xs text-slate-400">{f.key}</span>
							</td>
							{#each [["can_view", "Lihat"], ["can_create", "Tambah"], ["can_edit", "Ubah"], ["can_delete", "Hapus"]] as [field, lbl] (field)}
								<td class="px-3 py-2 text-center">
									{#if field !== "can_view" && f.view.readonly}
										<span class="text-xs text-slate-300">-</span>
									{:else}
										<input
											type="checkbox"
											aria-label="{lbl} {f.label}"
											class="size-4 accent-teal-700"
											checked={g[field as "can_view"]}
											onchange={() => toggleFeatureGrant(f.key, f.view.readonly, field as "can_view")}
										/>
									{/if}
								</td>
							{/each}
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
	{/if}
{:else if tab === "persetujuan"}
	<div class="mb-4">
		<Banner tone="info">
			Saat kebijakan aktif pada suatu fitur, tindakan tambah/ubah/hapus oleh peran yang tidak memiliki izin memutuskan persetujuan akan masuk ke antrean <strong>Kotak persetujuan</strong> secara berurutan dari langkah 1 hingga langkah terakhir.
		</Banner>
	</div>

	{#if policies.length === 0}
		<EmptyState
			icon="clipboard-check"
			title="Belum ada kebijakan persetujuan CRUD"
			description="Tambahkan kebijakan berjenjang (mis. Staf TU -> Kepala Sekolah -> Admin Yayasan) untuk mengawasi perubahan data penting."
		>
			{#snippet children()}
				<Button variant="primary" icon="plus" onclick={() => openPolicyModal()}>Tambah kebijakan</Button>
			{/snippet}
		</EmptyState>
	{:else}
		<div class="overflow-x-auto rounded-lg border border-slate-200 bg-white">
			<table class="min-w-full text-sm">
				<thead class="bg-slate-50 text-left text-xs font-semibold text-slate-600 uppercase">
					<tr>
						<th class="px-3 py-2.5">Fitur</th>
						<th class="px-3 py-2.5">Aksi yang diawasi</th>
						<th class="px-3 py-2.5">Urutan penyetuju berjenjang</th>
						<th class="px-3 py-2.5 text-right"><span class="sr-only">Aksi</span></th>
					</tr>
				</thead>
				<tbody class="divide-y divide-slate-100">
					{#each policies as p (p.id)}
						<tr>
							<td class="px-3 py-2.5">
								<span class="font-medium text-slate-900">{featureLabel(p.feature_key)}</span>
								<span class="block font-mono text-xs text-slate-500">{p.feature_key}</span>
							</td>
							<td class="px-3 py-2.5">
								<div class="flex flex-wrap gap-1">
									{#each p.actions as act (act)}
										<span class="rounded bg-slate-100 px-2 py-0.5 text-xs font-medium text-slate-700">{act}</span>
									{/each}
								</div>
							</td>
							<td class="px-3 py-2.5">
								<ol class="flex flex-wrap items-center gap-1.5 text-xs">
									{#each p.approver_roles as step, idx (idx)}
										{#if idx > 0}<Icon name="arrow-right" size={13} class="text-slate-400" />{/if}
										<li class="rounded-full bg-teal-50 px-2.5 py-0.5 font-medium text-teal-900">
											{idx + 1}. {roleByCode(step).label}
										</li>
									{/each}
								</ol>
							</td>
							<td class="px-3 py-2.5 text-right whitespace-nowrap">
								<Button size="sm" variant="ghost" icon="edit" onclick={() => openPolicyModal(p)}>Ubah</Button>
								<Button size="sm" variant="danger" icon="trash" onclick={() => void removePolicy(p.id)}>Hapus</Button>
							</td>
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
	{/if}
{/if}

<Dialog open={roleDialog} title="Buat peran kustom" size="lg" onClose={() => (roleDialog = false)}>
	<form id="custom-role-form" onsubmit={createCustomRole} class="space-y-4">
		<div class="grid gap-3 sm:grid-cols-2">
			<label class="block text-sm">
				<span class="mb-1 block font-medium text-slate-800">Nama peran</span>
				<input
					type="text"
					bind:value={newLabel}
					oninput={() => (newCode = slugify(newLabel))}
					placeholder="Mis. Wakil Kepala Kesiswaan"
					required
					class="min-h-11 w-full rounded-md border border-slate-300 px-3 text-sm"
				/>
			</label>
			<label class="block text-sm">
				<span class="mb-1 block font-medium text-slate-800">Kode peran</span>
				<input
					type="text"
					bind:value={newCode}
					required
					class="min-h-11 w-full rounded-md border border-slate-300 px-3 font-mono text-sm uppercase"
				/>
			</label>
		</div>
		<label class="block text-sm">
			<span class="mb-1 block font-medium text-slate-800">Deskripsi tugas (opsional)</span>
			<input type="text" bind:value={newDesc} class="min-h-11 w-full rounded-md border border-slate-300 px-3 text-sm" />
		</label>

		<div class="space-y-3">
			{#each GROUPS as g (g.label)}
				<fieldset class="rounded-lg border border-slate-200 p-3">
					<legend class="px-1 text-xs font-semibold text-slate-600">{g.label}</legend>
					<div class="grid gap-2 sm:grid-cols-2">
						{#each g.items as perm (perm)}
							<label class="flex items-center gap-2 text-sm text-slate-800">
								<input
									type="checkbox"
									class="size-4 accent-teal-700"
									checked={selectedPerms.includes(perm)}
									onchange={() =>
										(selectedPerms = selectedPerms.includes(perm)
											? selectedPerms.filter((x) => x !== perm)
											: [...selectedPerms, perm])}
								/>
								<span>{PERMISSION_LABELS[perm] ?? perm}</span>
							</label>
						{/each}
					</div>
				</fieldset>
			{/each}
		</div>
	</form>
	{#snippet footer()}
		<Button onclick={() => (roleDialog = false)}>Batal</Button>
		<Button
			variant="primary"
			loading={saving}
			onclick={() => (document.getElementById("custom-role-form") as HTMLFormElement | null)?.requestSubmit()}
		>
			Simpan peran
		</Button>
	{/snippet}
</Dialog>

<Dialog open={policyDialog} title="Kebijakan persetujuan CRUD berjenjang" onClose={() => (policyDialog = false)}>
	<form id="policy-form" onsubmit={savePolicy} class="space-y-4">
		<label class="block text-sm">
			<span class="mb-1 block font-medium text-slate-800">Target fitur</span>
			<select bind:value={polFeature} class="min-h-11 w-full rounded-md border border-slate-300 bg-white px-3 text-sm">
				{#each policyFeatures as pf (pf.key)}
					<option value={pf.key}>{pf.label}</option>
				{/each}
			</select>
		</label>

		<fieldset>
			<legend class="mb-1.5 text-sm font-medium text-slate-800">Aksi yang wajib disetujui</legend>
			<div class="flex flex-wrap gap-4 text-sm">
				{#each [["create", "Tambah data"], ["edit", "Ubah data"], ["delete", "Hapus data"]] as [act, lbl] (act)}
					<label class="flex items-center gap-2">
						<input
							type="checkbox"
							class="size-4 accent-teal-700"
							checked={polActions.includes(act)}
							onchange={() =>
								(polActions = polActions.includes(act)
									? polActions.filter((x) => x !== act)
									: [...polActions, act])}
						/>
						<span>{lbl}</span>
					</label>
				{/each}
			</div>
		</fieldset>

		<div>
			<div class="mb-2 flex items-center justify-between">
				<span class="text-sm font-medium text-slate-800">Urutan peran penyetuju</span>
				<Button
					size="sm"
					icon="plus"
					onclick={() => (polSteps = [...polSteps, adminApproverRoles[0]?.code ?? "PRINCIPAL"])}
				>
					Tambah langkah
				</Button>
			</div>
			<ol class="space-y-2">
				{#each polSteps as step, idx (idx)}
					<li class="flex items-center gap-2">
						<span class="grid size-7 shrink-0 place-items-center rounded-full bg-teal-50 text-xs font-semibold text-teal-900">
							{idx + 1}
						</span>
						<select
							value={step}
							aria-label="Penyetuju langkah {idx + 1}"
							onchange={(e) => (polSteps = polSteps.map((s, i) => (i === idx ? e.currentTarget.value : s)))}
							class="min-h-10 flex-1 rounded-md border border-slate-300 bg-white px-3 text-sm"
						>
							{#each adminApproverRoles as ar (ar.code)}
								<option value={ar.code}>{ar.label} ({ar.code})</option>
							{/each}
						</select>
						{#if polSteps.length > 1}
							<Button
								size="sm"
								variant="ghost"
								icon="trash"
								label="Hapus langkah {idx + 1}"
								onclick={() => (polSteps = polSteps.filter((_, i) => i !== idx))}
							/>
						{/if}
					</li>
				{/each}
			</ol>
		</div>
	</form>
	{#snippet footer()}
		<Button onclick={() => (policyDialog = false)}>Batal</Button>
		<Button
			variant="primary"
			loading={saving}
			onclick={() => (document.getElementById("policy-form") as HTMLFormElement | null)?.requestSubmit()}
		>
			Simpan kebijakan
		</Button>
	{/snippet}
</Dialog>
