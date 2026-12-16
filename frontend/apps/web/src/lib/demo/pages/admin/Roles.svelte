<script lang="ts">
	// Peran & izin: kartu per peran (tugas, menu yang tampil, batas tegas), matriks izin, dan peran kustom.
	// Peran staf dipecah per fungsi agar jelas siapa mengerjakan apa (TU, operator, pustakawan, sarpras, ...).
	import { ALL_PERMISSIONS, allRoles, featureActions, featureKey, PERMISSION_LABELS, roleByCode, TARGET_PERMISSIONS } from "../../core/permissions";
	import { approvalPolicies, customRoles, deleteApprovalPolicy, deleteCustomRole, FEATURE_ACTIONS, resetRoleAccess, saveApprovalPolicy, saveCustomRole, saveRoleFeature, type ApprovalPolicy, type CustomRole, type FeatureAction } from "../../core/customRoles.svelte";
	import type { Permission } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { ALL_UNITS, UNITS, unitInfo } from "../../data/units";
	import { MODULES, moduleByCode } from "../../modules/registry";
	import type { ViewConfig } from "../../modules/types";
	import { demo } from "../../state/demo.svelte";
	import { createQuery, perform } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import Dialog from "../../ui/Dialog.svelte";
	import EmptyState from "../../ui/EmptyState.svelte";
	import Icon from "../../ui/Icon.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import Tabs from "../../ui/Tabs.svelte";

	let tab = $state("peran");
	let showInactive = $state(false);
	const manager = $derived(demo.can("MANAGE"));
	const query = createQuery(() => (manager ? allRoles().filter((r) => showInactive || r.module === null || demo.isActive(r.module)) : [roleByCode(demo.adminRole)]));
	const customs = $derived(customRoles());

	// Izin dikelompokkan memakai bahasa tugas agar pengelola tidak perlu menghafal kode.
	const GROUPS: { label: string; items: Permission[] }[] = [
		{ label: "Sistem & persetujuan", items: ["MANAGE", "APPROVE"] },
		{ label: "Keuangan", items: ["FINANCE_READ", "FINANCE_WRITE"] },
		{ label: "Toko & sarana prasarana", items: ["STORE_SELL", "STORE_MANAGE", "ASSET_MANAGE"] },
		{ label: "SDM & persuratan", items: ["HR_READ", "HR_WRITE", "LETTER_PROCESS"] },
		{ label: "Akademik", items: ["ACADEMIC_READ", "ACADEMIC_WRITE"] },
		{ label: "Konseling", items: ["COUNSELING_READ", "COUNSELING_WRITE"] },
		{ label: "Konten & portal", items: ["CONTENT_PUBLISH", "PORTAL_SELF", "SELF_SERVICE"] },
	];
	const grouped = new Set(GROUPS.flatMap((g) => g.items));
	const rest = ALL_PERMISSIONS.filter((p) => !grouped.has(p));
	if (rest.length) GROUPS.push({ label: "Izin lain", items: rest });

	let draft = $state<{ code: string; label: string; description: string; grants: Permission[]; unit_id: string } | null>(null);
	let editingCode = $state<string | null>(null);
	let errors = $state<Record<string, string>>({});
	let saving = $state(false);
	let deleting = $state<CustomRole | null>(null);
	let deletingBusy = $state(false);
	// Akses fitur per peran (bawaan & kustom) dan kebijakan persetujuan CRUD.
	let accessCode = $state("INSTITUTION_ADMIN");
	let accessQuery = $state("");
	let policyDraft = $state<ApprovalPolicy | null>(null);
	let editingFeature = $state<string | null>(null);
	let policyError = $state<string | null>(null);

	const roleOptions = $derived(allRoles());
	const features = MODULES.flatMap((m) => m.views.filter((v) => !v.hidden).map((v) => ({ module: m.label, view: v, key: featureKey(v), label: `${m.label} · ${v.label}` })));
	const shownFeatures = $derived(features.filter((f) => !accessQuery.trim() || f.label.toLowerCase().includes(accessQuery.trim().toLowerCase())));
	const policyFeatures = $derived([{ key: "*", label: "Semua fitur (kebijakan dasar)" }, ...features.map((f) => ({ key: f.key, label: f.label }))]);
	const adminRoles = $derived(allRoles().filter((r) => r.area === "admin"));
	const policies = $derived(approvalPolicies());

	function featureLabel(key: string): string {
		return features.find((f) => f.key === key)?.label ?? key;
	}

	function toggleFeature(f: { key: string; view: ViewConfig }, action: FeatureAction) {
		const current = featureActions(accessCode, f.view);
		saveRoleFeature(accessCode, f.key, current.includes(action) ? current.filter((a) => a !== action) : [...current, action]);
	}

	function openPolicy(p?: ApprovalPolicy) {
		editingFeature = p?.feature ?? null;
		policyDraft = p ? { feature: p.feature, actions: [...p.actions], steps: [...p.steps] } : { feature: "*", actions: ["create", "edit", "delete"], steps: ["PRINCIPAL"] };
		policyError = null;
	}

	function togglePolicyAction(action: FeatureAction) {
		if (!policyDraft) return;
		policyDraft.actions = policyDraft.actions.includes(action) ? policyDraft.actions.filter((a) => a !== action) : [...policyDraft.actions, action];
	}

	function addStep() {
		if (policyDraft) policyDraft.steps = [...policyDraft.steps, adminRoles[0]?.code ?? "PRINCIPAL"];
	}

	function setStep(index: number, code: string) {
		if (!policyDraft) return;
		policyDraft.steps = policyDraft.steps.map((s, i) => (i === index ? code : s));
	}

	function setPolicyFeature(feature: string) {
		if (policyDraft) policyDraft.feature = feature;
	}

	function removeStep(index: number) {
		if (policyDraft) policyDraft.steps = policyDraft.steps.filter((_, i) => i !== index);
	}

	function savePolicy() {
		if (!policyDraft) return;
		const draft: ApprovalPolicy = { feature: policyDraft.feature, actions: [...policyDraft.actions], steps: policyDraft.steps.filter(Boolean) };
		if (!draft.actions.length) policyError = "Pilih minimal satu aksi.";
		else if (!draft.steps.length) policyError = "Tambahkan minimal satu penyetuju.";
		else if (approvalPolicies().some((p) => p.feature === draft.feature && draft.feature !== editingFeature)) policyError = "Fitur ini sudah punya kebijakan; ubah yang ada.";
		else {
			saveApprovalPolicy(draft);
			policyDraft = null;
			editingFeature = null;
			demo.toast("Kebijakan persetujuan disimpan.", "success");
		}
	}

	function users(code: string): number {
		return db.count("core_users", (u) => u.role_code === code && u.status !== "DISABLED");
	}

	function become(code: string, label: string) {
		demo.adminRole = code;
		demo.persist();
		demo.toast(`Melihat sebagai ${label}`, "info", "Menu kiri sekarang hanya berisi modul tugas peran ini.");
	}

	function unitLabel(id: string): string {
		return id === ALL_UNITS ? "Semua lembaga (yayasan)" : (unitInfo(id)?.name ?? id);
	}

	function slugify(label: string): string {
		return label
			.normalize("NFKD")
			.replace(/[^A-Za-z0-9]+/g, "_")
			.replace(/^_+|_+$/g, "")
			.toUpperCase()
			.slice(0, 40);
	}

	function openNew() {
		editingCode = null;
		draft = { code: "", label: "", description: "", grants: [], unit_id: demo.activeUnitFor("admin") };
		errors = {};
	}

	function openEdit(role: CustomRole) {
		editingCode = role.code;
		draft = { code: role.code, label: role.label, description: role.description, grants: [...role.grants], unit_id: role.unit_id };
		errors = {};
	}

	function setLabel(value: string) {
		if (!draft) return;
		const auto = !draft.code || draft.code === slugify(draft.label);
		draft.label = value;
		if (auto) draft.code = slugify(value);
	}

	function setCode(value: string) {
		if (draft) draft.code = value.toUpperCase();
	}

	function toggle(p: Permission) {
		if (!draft) return;
		draft.grants = draft.grants.includes(p) ? draft.grants.filter((g) => g !== p) : [...draft.grants, p];
	}

	async function save() {
		if (!draft) return;
		const role = { ...draft, label: draft.label.trim(), description: draft.description.trim(), grants: [...draft.grants] };
		const e: Record<string, string> = {};
		if (!role.label) e.label = "Nama peran wajib diisi.";
		if (!role.code.trim()) e.code = "Kode peran wajib diisi.";
		else if (!/^[A-Z][A-Z0-9_]{2,39}$/.test(role.code)) e.code = "Kode: huruf besar, angka, garis bawah; 3–40 karakter.";
		else if (allRoles().some((r) => r.code === role.code && r.code !== editingCode)) e.code = "Kode sudah dipakai peran lain.";
		if (role.grants.length === 0) e.grants = "Pilih minimal satu izin.";
		errors = e;
		if (Object.keys(e).length) return;
		saving = true;
		const res = await perform(() => saveCustomRole(role), { success: `Peran ${role.label} tersimpan; bisa ditugaskan di ${unitLabel(role.unit_id)}.` });
		saving = false;
		if (res.ok) {
			draft = null;
			editingCode = null;
		}
	}

	async function confirmDelete() {
		if (!deleting) return;
		const role = deleting;
		deletingBusy = true;
		const res = await perform(() => deleteCustomRole(role.code), { success: `Peran ${role.label} dihapus.` });
		deletingBusy = false;
		if (!res.ok) return;
		if (demo.adminRole === role.code) {
			demo.adminRole = "INSTITUTION_ADMIN";
			demo.persist();
		}
		deleting = null;
	}
</script>

<PageHeader title={manager ? "Peran & izin" : "Peran saya"} description={manager ? "Setiap peran punya tugas, menu, dan batas yang jelas; peran kustom dibuat sendiri per lembaga. Peran bertanda target diusulkan untuk backend (ROLE_SPECS)." : "Tugas, menu, dan batas akses akun Anda."} icon="shield" crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: manager ? "Peran & izin" : "Peran saya" }]}>
	{#snippet actions()}{#if manager}<label class="flex min-h-11 items-center gap-2 rounded-md border border-slate-300 bg-white px-3 text-sm"><input type="checkbox" bind:checked={showInactive} class="size-4 accent-teal-700" />Peran modul nonaktif</label>{/if}{/snippet}
</PageHeader>

{#if manager}<Tabs tabs={[{ key: "peran", label: "Tugas per peran" }, { key: "matriks", label: "Matriks izin" }, { key: "akses", label: "Akses fitur" }, { key: "persetujuan", label: "Persetujuan CRUD" }, { key: "kustom", label: "Peran kustom", count: customs.length }]} active={tab} onChange={(k) => (tab = k)} />{/if}

<QueryView {query} skeleton="cards">
	{#snippet children(roles)}
		{#if tab === "kustom" && manager}
			<div class="mb-3 flex flex-wrap items-end justify-between gap-3">
				<div class="min-w-60 flex-1">
					<p class="text-sm text-slate-700">Peran kustom adalah gabungan izin pilihan Anda untuk satu lembaga (atau seluruh yayasan). Setelah dibuat, peran tampil di <a class="text-teal-800 underline" href="/demo/admin/users">Pengguna &amp; penugasan</a>, matriks izin, dan panel demo.</p>
					<p class="mt-1 text-xs text-slate-500">Disimpan di peramban demo; backend belum punya tabel peran kustom.</p>
				</div>
				<Button variant="primary" icon="plus" onclick={openNew}>Buat peran kustom</Button>
			</div>
			{#if customs.length === 0}
				<EmptyState icon="shield" title="Belum ada peran kustom" description="Buat peran seperti Wakil Kepala Kesiswaan atau Bendahara Pondok dengan izin yang tepat.">
					<Button variant="primary" icon="plus" onclick={openNew}>Buat peran kustom</Button>
				</EmptyState>
			{:else}
				<div class="grid gap-3 md:grid-cols-2 xl:grid-cols-3">
					{#each customs as role (role.code)}
						<article class="flex min-w-0 flex-col rounded-lg border bg-white p-4 {demo.adminRole === role.code ? 'border-teal-600 ring-1 ring-teal-600' : 'border-slate-200'}">
							<header class="flex items-start gap-2">
								<span class="grid size-9 shrink-0 place-items-center rounded-full bg-slate-100 text-slate-600"><Icon name="shield" size={17} /></span>
								<div class="min-w-0 flex-1">
									<h2 class="text-sm font-semibold break-words text-slate-900">{role.label}</h2>
									<p class="text-xs text-slate-500"><span class="font-mono">{role.code}</span> · {unitLabel(role.unit_id)} · {users(role.code)} akun</p>
								</div>
								<span class="shrink-0 rounded bg-amber-100 px-1.5 py-0.5 text-[10px] font-semibold text-amber-900">target</span>
							</header>
							<p class="mt-2 text-sm text-slate-700">{role.description || "Tanpa deskripsi tugas."}</p>
							<p class="mt-3 text-xs font-semibold tracking-wide text-slate-500 uppercase">Izin</p>
							<p class="mt-1 flex flex-wrap gap-1">{#each role.grants as g}<span class="rounded-full px-2 py-0.5 text-[11px] {TARGET_PERMISSIONS.has(g) ? 'bg-amber-50 text-amber-900 ring-1 ring-amber-200' : 'bg-teal-50 text-teal-900'}">{PERMISSION_LABELS[g]}</span>{/each}</p>
							<div class="mt-auto flex flex-wrap gap-1 pt-3">
								<Button size="sm" icon="edit" onclick={() => openEdit(role)}>Ubah</Button>
								<Button size="sm" variant="danger" icon="trash" reason={users(role.code) ? "Pindahkan pengguna ke peran lain dulu." : null} onclick={() => (deleting = role)}>Hapus</Button>
								<Button size="sm" variant={demo.adminRole === role.code ? "subtle" : "secondary"} disabled={demo.adminRole === role.code} onclick={() => become(role.code, role.label)}>{demo.adminRole === role.code ? "Peran aktif" : "Lihat sebagai"}</Button>
							</div>
						</article>
					{/each}
				</div>
				<div class="mt-4"><Banner tone="info">Peran kustom memakai izin yang sama dengan tab <b>Matriks izin</b>. Pemegangnya hanya melihat modul dan tombol yang izinnya dicentang; izin bertanda kuning belum ada di server.</Banner></div>
			{/if}
		{:else if tab === "akses" && manager}
			<div class="mb-3 flex flex-wrap items-end gap-3">
				<label class="block text-sm">
					<span class="mb-1 block font-medium">Peran</span>
					<select bind:value={accessCode} class="min-h-11 rounded-md border border-slate-300 bg-white px-3">
						{#each roleOptions as r (r.code)}<option value={r.code}>{r.label}{r.target ? " (target)" : ""}</option>{/each}
					</select>
				</label>
				<label class="block min-w-48 flex-1 text-sm">
					<span class="mb-1 block font-medium">Cari fitur</span>
					<input bind:value={accessQuery} class="min-h-11 w-full rounded-md border border-slate-300 px-3" placeholder="mis. siswa, tagihan, jadwal" />
				</label>
				<Button onclick={() => { resetRoleAccess(accessCode); demo.toast(`Akses ${roleByCode(accessCode).label} kembali ke bawaan.`, "info"); }}>Kembalikan ke bawaan</Button>
			</div>
			<Banner tone="info">Centang aksi yang boleh dilakukan peran ini pada tiap fitur. Bila fitur diwajibkan persetujuan (tab <b>Persetujuan CRUD</b>), aksi tadi masuk antrean penyetuju, bukan langsung tersimpan.</Banner>
			<div class="mt-3 overflow-x-auto rounded-lg border border-slate-200 bg-white">
				<table class="w-full min-w-[720px] text-sm">
					<caption class="sr-only">Akses fitur per peran</caption>
					<thead class="bg-slate-50 text-xs text-slate-600">
						<tr><th scope="col" class="px-3 py-2 text-left">Fitur</th>{#each FEATURE_ACTIONS as a}<th scope="col" class="px-2 py-2 text-center font-medium">{a.label}</th>{/each}</tr>
					</thead>
					<tbody>
						{#each shownFeatures as f (f.key)}
							{@const actions = featureActions(accessCode, f.view)}
							<tr class="border-t border-slate-100">
								<th scope="row" class="px-3 py-2 text-left font-medium">{f.label}</th>
								{#each FEATURE_ACTIONS as a}
									{@const disabled = a.key === "create" ? !!f.view.readonly || f.view.create === false : a.key === "view" ? false : !!f.view.readonly}
									<td class="px-2 py-2 text-center"><input type="checkbox" class="size-4 accent-teal-700" checked={actions.includes(a.key)} {disabled} onchange={() => toggleFeature(f, a.key)} aria-label={`${a.label} ${f.label}`} /></td>
								{/each}
							</tr>
						{/each}
					</tbody>
				</table>
			</div>
			{#if shownFeatures.length === 0}<p class="mt-3 text-sm text-slate-600">Tidak ada fitur yang cocok dengan pencarian.</p>{/if}
		{:else if tab === "persetujuan" && manager}
			<div class="mb-3 flex flex-wrap items-end justify-between gap-3">
				<p class="max-w-2xl text-sm text-slate-700">Tentukan fitur yang setiap tambah/ubah/hapusnya harus disetujui, dan siapa penyetujunya secara berurutan. Pemegang izin <b>Memutuskan persetujuan</b> tidak melewati antrean ini.</p>
				<Button variant="primary" icon="plus" onclick={() => openPolicy()}>Tambah kebijakan</Button>
			</div>
			{#if policies.length === 0}
				<EmptyState icon="check-circle" title="Belum ada kebijakan" description="Tanpa kebijakan, perubahan data langsung tersimpan bila peran punya akses fiturnya.">
					<Button variant="primary" icon="plus" onclick={() => openPolicy()}>Tambah kebijakan</Button>
				</EmptyState>
			{:else}
				<div class="grid gap-3 md:grid-cols-2">
					{#each policies as p (p.feature)}
						<article class="rounded-lg border border-slate-200 bg-white p-4">
							<header class="flex items-start justify-between gap-2">
								<div class="min-w-0"><h2 class="text-sm font-semibold break-words text-slate-900">{p.feature === "*" ? "Semua fitur (kebijakan dasar)" : featureLabel(p.feature)}</h2><p class="font-mono text-[11px] text-slate-500">{p.feature}</p></div>
								<span class="shrink-0 rounded bg-teal-50 px-1.5 py-0.5 text-[10px] font-semibold text-teal-900">{p.steps.length} langkah</span>
							</header>
							<p class="mt-2 text-xs text-slate-500">Aksi wajib persetujuan</p>
							<p class="mt-1 flex flex-wrap gap-1">{#each p.actions as a}<span class="rounded-full bg-slate-100 px-2 py-0.5 text-[11px]">{FEATURE_ACTIONS.find((x) => x.key === a)?.label ?? a}</span>{/each}</p>
							<p class="mt-3 text-xs text-slate-500">Penyetuju berurutan</p>
							<ol class="mt-1 flex flex-wrap items-center gap-1 text-xs">{#each p.steps as code, i (i)}{#if i > 0}<li aria-hidden="true" class="text-slate-300">→</li>{/if}<li class="rounded-full bg-teal-50 px-2 py-0.5 text-teal-900">{roleByCode(code).label}</li>{/each}</ol>
							<div class="mt-3 flex flex-wrap gap-1"><Button size="sm" icon="edit" onclick={() => openPolicy(p)}>Ubah</Button><Button size="sm" variant="danger" icon="trash" onclick={() => { deleteApprovalPolicy(p.feature); demo.toast("Kebijakan persetujuan dihapus.", "info"); }}>Hapus</Button></div>
						</article>
					{/each}
				</div>
			{/if}
		{:else if tab === "peran" || !manager}
			<div class="grid gap-3 md:grid-cols-2 xl:grid-cols-3">
				{#each roles as r (r.code)}
					{@const inactive = r.module !== null && !demo.isActive(r.module)}
					<article class="flex min-w-0 flex-col rounded-lg border bg-white p-4 {r.code === demo.adminRole ? 'border-teal-600 ring-1 ring-teal-600' : 'border-slate-200'} {inactive ? 'opacity-60' : ''}">
						<header class="flex items-start gap-2">
							<span class="grid size-9 shrink-0 place-items-center rounded-full bg-slate-100 text-slate-600"><Icon name={r.area === "admin" ? "shield" : r.area === "guru" ? "school" : "user"} size={17} /></span>
							<div class="min-w-0 flex-1">
								<h2 class="text-sm font-semibold break-words text-slate-900">{r.label}</h2>
								<p class="text-xs text-slate-500"><span class="font-mono">{r.code}</span> · {r.module ? (moduleByCode(r.module)?.label ?? r.module) : customs.some((c) => c.code === r.code) ? "Peran kustom" : "Peran inti"} · {users(r.code)} akun</p>
							</div>
							{#if r.target}<span class="shrink-0 rounded bg-amber-100 px-1.5 py-0.5 text-[10px] font-semibold text-amber-900">target</span>{/if}
						</header>
						<p class="mt-2 text-sm text-slate-700">{r.description}</p>
						{#if r.duties?.length}
							<p class="mt-3 text-xs font-semibold tracking-wide text-slate-500 uppercase">Tugas utama</p>
							<ul class="mt-1 space-y-1 text-sm text-slate-700">{#each r.duties as d}<li class="flex gap-2"><Icon name="check" size={14} class="mt-0.5 text-emerald-600" />{d}</li>{/each}</ul>
						{/if}
						<p class="mt-3 text-xs font-semibold tracking-wide text-slate-500 uppercase">Menu yang tampil</p>
						<p class="mt-1 flex flex-wrap gap-1">
							{#if r.modules}
								{#each r.modules as code}<span class="rounded bg-slate-100 px-1.5 py-0.5 text-xs text-slate-700">{moduleByCode(code)?.label ?? code}</span>{/each}
							{:else if r.area === "admin"}<span class="text-xs text-slate-600">Semua modul sesuai izin</span>
							{:else}<span class="text-xs text-slate-600">Ruang/portal {r.area}</span>{/if}
						</p>
						{#if r.limits?.length}<p class="mt-3 flex gap-1.5 text-xs text-rose-800"><Icon name="lock" size={14} />{r.limits.join(" · ")}</p>{/if}
						<p class="mt-3 flex flex-wrap gap-1">{#each r.grants as g}<span class="rounded-full px-2 py-0.5 text-[11px] {TARGET_PERMISSIONS.has(g) ? 'bg-amber-50 text-amber-900 ring-1 ring-amber-200' : 'bg-teal-50 text-teal-900'}">{PERMISSION_LABELS[g]}</span>{/each}</p>
						{#if manager && r.area === "admin"}<div class="mt-auto pt-3"><Button size="sm" variant={r.code === demo.adminRole ? "subtle" : "secondary"} disabled={r.code === demo.adminRole} onclick={() => become(r.code, r.label)}>{r.code === demo.adminRole ? "Peran aktif" : "Lihat sebagai peran ini"}</Button></div>{/if}
					</article>
				{/each}
			</div>
			{#if manager}<div class="mt-4"><Banner tone="info">Staf dipecah per fungsi: <b>Staf Tata Usaha</b> (persuratan, buku induk, mutasi, presensi), <b>Operator Data</b> (Dapodik/EMIS/PDDIKTI), <b>Pustakawan</b>, <b>Sarpras</b>, <b>Musyrif</b>, <b>UKS/Poskestren</b>, <b>Kasir Toko</b>, dan <b>Pengelola Toko</b>. Kasir toko tidak lagi memegang izin keuangan sekolah.</Banner></div>{/if}
		{:else}
			<div class="overflow-x-auto rounded-lg border border-slate-200 bg-white">
				<table class="w-full min-w-[1100px] text-sm">
					<caption class="sr-only">Matriks peran dan izin</caption>
					<thead class="bg-slate-50 text-xs text-slate-600">
						<tr><th scope="col" class="sticky left-0 z-10 bg-slate-50 px-3 py-2 text-left">Peran</th><th scope="col" class="px-2 py-2 text-right">Akun</th>{#each ALL_PERMISSIONS as p}<th scope="col" class="px-1 py-2 text-center font-medium"><span class="block w-16 text-[10px] leading-tight {TARGET_PERMISSIONS.has(p) ? 'text-amber-800' : ''}">{PERMISSION_LABELS[p]}</span></th>{/each}</tr>
					</thead>
					<tbody>
						{#each roles as r (r.code)}
							<tr class="border-t border-slate-100">
								<th scope="row" class="sticky left-0 bg-white px-3 py-2 text-left font-medium">{r.label}{#if r.target}<span class="ml-1 rounded bg-amber-100 px-1 text-[10px] text-amber-900">target</span>{/if}<span class="block font-mono text-[10px] font-normal text-slate-500">{r.code}</span></th>
								<td class="px-2 py-2 text-right tabular-nums">{users(r.code)}</td>
								{#each ALL_PERMISSIONS as p}<td class="px-1 py-2 text-center">{#if r.grants.includes(p)}<Icon name="check" size={16} class="mx-auto text-emerald-600" label="Ya" />{:else}<span class="text-slate-300" aria-label="Tidak">·</span>{/if}</td>{/each}
							</tr>
						{/each}
					</tbody>
				</table>
			</div>
			<div class="mt-4"><Banner tone="warning">Izin bertanda kuning (Persuratan, Kasir toko, Kelola toko, Kelola sarpras) adalah usulan untuk ROLE_GRANTS backend; saat ini surat masih memakai HR_* dan toko/aset memakai FINANCE_* di server.</Banner></div>
		{/if}
	{/snippet}
</QueryView>

<Dialog open={!!draft} title={editingCode ? `Ubah peran ${editingCode}` : "Buat peran kustom"} description="Pilih izin; menu dan tombol pemegang peran mengikuti centang ini." onClose={() => (draft = null)} size="lg">
	{#if draft}
		<div class="space-y-4">
			<div class="grid gap-3 sm:grid-cols-2">
				<label class="block text-sm">
					<span class="mb-1 block font-medium">Nama peran <span class="text-rose-600">*</span></span>
					<input value={draft.label} oninput={(e) => setLabel(e.currentTarget.value)} class="min-h-11 w-full rounded-md border px-3 {errors.label ? 'border-rose-400' : 'border-slate-300'}" placeholder="mis. Wakil Kepala Kesiswaan" />
					{#if errors.label}<span class="mt-1 block text-xs text-rose-700">{errors.label}</span>{/if}
				</label>
				<label class="block text-sm">
					<span class="mb-1 block font-medium">Kode</span>
					<input value={draft.code} disabled={!!editingCode} oninput={(e) => setCode(e.currentTarget.value)} class="min-h-11 w-full rounded-md border border-slate-300 px-3 font-mono disabled:bg-slate-100 disabled:text-slate-500" placeholder="WAKA_KESISWAAN" />
					{#if errors.code}<span class="mt-1 block text-xs text-rose-700">{errors.code}</span>{:else}<span class="mt-1 block text-xs text-slate-500">{editingCode ? "Kode tidak dapat diubah agar penugasan pengguna tetap sah." : "Otomatis dari nama; huruf besar, angka, garis bawah."}</span>{/if}
				</label>
				<label class="block text-sm sm:col-span-2">
					<span class="mb-1 block font-medium">Deskripsi tugas</span>
					<textarea bind:value={draft.description} rows="2" class="w-full rounded-md border border-slate-300 px-3 py-2" placeholder="Apa yang dikerjakan pemegang peran ini?"></textarea>
				</label>
				<label class="block text-sm sm:col-span-2">
					<span class="mb-1 block font-medium">Berlaku di</span>
					<select bind:value={draft.unit_id} class="min-h-11 w-full rounded-md border border-slate-300 bg-white px-3">
						<option value={ALL_UNITS}>Semua lembaga (yayasan)</option>
						{#each UNITS as u (u.id)}<option value={u.id}>{u.name}</option>{/each}
					</select>
				</label>
			</div>
			<div>
				<p class="text-sm font-medium">Izin <span class="text-rose-600">*</span></p>
				{#if errors.grants}<p class="mt-1 text-xs text-rose-700">{errors.grants}</p>{/if}
				<div class="mt-2 grid gap-3 sm:grid-cols-2">
					{#each GROUPS as group (group.label)}
						<fieldset class="rounded-md border border-slate-200 p-3">
							<legend class="px-1 text-xs font-semibold tracking-wide text-slate-500 uppercase">{group.label}</legend>
							{#each group.items as p (p)}
								<label class="flex min-h-9 items-center gap-2 text-sm">
									<input type="checkbox" class="size-4 accent-teal-700" checked={draft.grants.includes(p)} onchange={() => toggle(p)} />
									<span class="min-w-0">{PERMISSION_LABELS[p]}</span>
								</label>
							{/each}
						</fieldset>
					{/each}
				</div>
			</div>
		</div>
	{/if}
	{#snippet footer()}
		<Button onclick={() => (draft = null)} disabled={saving}>Batal</Button>
		<Button variant="primary" loading={saving} onclick={save}>{editingCode ? "Simpan perubahan" : "Buat peran"}</Button>
	{/snippet}
</Dialog>

<Dialog open={!!deleting} title="Hapus peran kustom?" description={deleting ? `${deleting.label} (${deleting.code})` : undefined} onClose={() => (deleting = null)} size="sm">
	<p class="text-sm text-slate-700">Peran hilang dari pilihan penugasan dan matriks izin. Pengguna yang masih memegang peran ini harus dipindahkan ke peran lain lebih dulu.</p>
	{#snippet footer()}
		<Button onclick={() => (deleting = null)} disabled={deletingBusy}>Batal</Button>
		<Button variant="danger" loading={deletingBusy} onclick={confirmDelete}>Hapus peran</Button>
	{/snippet}
</Dialog>

<Dialog open={!!policyDraft} title={editingFeature ? "Ubah kebijakan persetujuan" : "Tambah kebijakan persetujuan"} description="Perubahan yang diajukan baru diterapkan setelah seluruh langkah menyetujui." onClose={() => (policyDraft = null)} size="lg">
	{#if policyDraft}
		<div class="space-y-4">
			<label class="block text-sm">
				<span class="mb-1 block font-medium">Fitur</span>
				<select value={policyDraft.feature} disabled={!!editingFeature} onchange={(e) => setPolicyFeature(e.currentTarget.value)} class="min-h-11 w-full rounded-md border border-slate-300 bg-white px-3 disabled:bg-slate-100 disabled:text-slate-500">
					{#each policyFeatures as f (f.key)}<option value={f.key}>{f.label}</option>{/each}
				</select>
			</label>
			<fieldset>
				<legend class="text-sm font-medium">Aksi yang wajib disetujui</legend>
				<div class="mt-1 flex flex-wrap gap-3">
					{#each FEATURE_ACTIONS.filter((a) => a.key !== "view") as a (a.key)}
						<label class="flex min-h-9 items-center gap-2 text-sm"><input type="checkbox" class="size-4 accent-teal-700" checked={policyDraft.actions.includes(a.key)} onchange={() => togglePolicyAction(a.key)} />{a.label}</label>
					{/each}
				</div>
			</fieldset>
			<fieldset>
				<legend class="text-sm font-medium">Penyetuju berurutan</legend>
				<div class="mt-1 space-y-2">
					{#each policyDraft.steps as step, i (i)}
						<div class="flex items-center gap-2">
							<span class="w-16 shrink-0 text-xs text-slate-500">Langkah {i + 1}</span>
							<select value={step} onchange={(e) => setStep(i, e.currentTarget.value)} class="min-h-9 flex-1 rounded-md border border-slate-300 bg-white px-2 text-sm">
								{#each adminRoles as r (r.code)}<option value={r.code}>{r.label}</option>{/each}
							</select>
							<Button size="sm" variant="ghost" icon="trash" onclick={() => removeStep(i)}>Hapus</Button>
						</div>
					{/each}
				</div>
				<Button size="sm" icon="plus" class="mt-2" onclick={addStep}>Tambah penyetuju</Button>
			</fieldset>
			{#if policyError}<p class="text-sm text-rose-700">{policyError}</p>{/if}
		</div>
	{/if}
	{#snippet footer()}
		<Button onclick={() => (policyDraft = null)}>Batal</Button>
		<Button variant="primary" onclick={savePolicy}>Simpan kebijakan</Button>
	{/snippet}
</Dialog>
