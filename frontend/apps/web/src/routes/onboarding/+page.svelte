<script lang="ts">
	// Profil ruang kerja & unit lembaga — selaras dengan `/demo/admin/workspace` (`lib/demo/pages/admin/Workspace.svelte`),
	// sekaligus mendukung pembuatan ruang kerja pertama pada instalasi baru.
	import { onMount } from "svelte";
	import { goto } from "$app/navigation";
	import { type InstitutionDto, type InstitutionTypeDto, PostrenApiError, type WorkspaceOptions } from "@postren/api-client";
	import { getTerminology } from "@postren/i18n-terms";
	import { createFoundationSchema, createInstitutionSchema } from "@postren/schemas";
	import Banner from "../../lib/demo/ui/Banner.svelte";
	import Button from "../../lib/demo/ui/Button.svelte";
	import { CAPABILITY_OPTIONS } from "../../lib/app/institutionCapabilities";
	import Dialog from "../../lib/demo/ui/Dialog.svelte";
	import Icon from "../../lib/demo/ui/Icon.svelte";
	import PageHeader from "../../lib/demo/ui/PageHeader.svelte";
	import StatusBadge from "../../lib/demo/ui/StatusBadge.svelte";
	import { session } from "#lib";

	type Category = "FORMAL" | "PESANTREN" | "DINIYAH" | "NON_FORMAL" | "HIGHER_ED";

	const CATEGORIES: { value: Category; label: string }[] = [
		{ value: "FORMAL", label: "Sekolah formal (PAUD/TK/SD/SMP/SMA/SMK/Madrasah)" },
		{ value: "PESANTREN", label: "Pondok pesantren" },
		{ value: "DINIYAH", label: "Pendidikan diniyah (PDF / MDT / SPM)" },
		{ value: "NON_FORMAL", label: "Kursus / non-formal (LKP/PKBM)" },
		{ value: "HIGHER_ED", label: "Perguruan tinggi / Ma'had Aly" },
	];

	const DINIYAH_TYPES = [
		{ value: "PDF", label: "PDF · Pendidikan Diniyah Formal (wajib di pesantren)" },
		{ value: "MDT", label: "MDT · Madrasah Diniyah Takmiliyah" },
		{ value: "SPM", label: "SPM · Satuan Pendidikan Mu'adalah (wajib di pesantren)" },
	];

	let options = $state<WorkspaceOptions | null>(null);
	let units = $state<InstitutionDto[]>([]);
	let loading = $state(true);
	let adding = $state(false);
	let mode = $state<"INSTITUTION" | "FOUNDATION">("INSTITUTION");
	let submitting = $state(false);
	let errorMessage = $state<string | null>(null);
	let notice = $state<string | null>(null);
	let rotatedToken = $state<string | null>(null);

	let code = $state("");
	let name = $state("");
	let category = $state<Category>("FORMAL");
	let diniyahType = $state<"PDF" | "MDT" | "SPM">("MDT");
	let parentInstitutionId = $state("");
	let calendar = $state<"MASEHI" | "HIJRI">("MASEHI");
	let subType = $state("");
	let capabilities = $state<string[]>([]);
	let types = $state<InstitutionTypeDto[]>([]);
	let npsn = $state("");
	let nsm = $state("");
	let nspp = $state("");
	let nsmd = $state("");
	let tokenMode = $state<"POSTREN" | "YAYASAN">("POSTREN");
	let postrenToken = $state("");
	let yayasanToken = $state("");

	const hasWorkspace = $derived(Boolean(session.activeContext));
	const foundationId = $derived(session.activeContext?.foundation_id ?? null);
	const underFoundation = $derived(Boolean(foundationId));
	const canManage = $derived(session.isSuperadmin || Boolean(session.activeContext?.role_code?.includes("ADMIN")));
	const pesantrenUnits = $derived(units.filter((u) => u.category === "PESANTREN"));
	const categoryTypes = $derived(types.filter((t) => t.category === category));

	function onCategoryChange(next: Category) {
		category = next;
		calendar = next === "PESANTREN" || next === "DINIYAH" ? "HIJRI" : "MASEHI";
		subType = "";
		if (next !== "DINIYAH") {
			parentInstitutionId = "";
		}
	}

	function unitIdentifiersText(u: InstitutionDto): string {
		const parts = [
			u.npsn ? `NPSN ${u.npsn}` : "",
			u.nsm ? `NSM ${u.nsm}` : "",
			u.nspp ? `NSPP ${u.nspp}` : "",
			u.nsmd ? `NSMD ${u.nsmd}` : "",
		].filter(Boolean);
		return parts.length ? parts.join(" · ") : "Tanpa nomor statistik";
	}

	function diniyahLabel(dt?: string | null): string {
		if (dt === "PDF") return "PDF (Diniyah Formal)";
		if (dt === "MDT") return "MDT (Madrasah Diniyah Takmiliyah)";
		if (dt === "SPM") return "SPM (Mu'adalah)";
		return "";
	}

	async function load() {
		loading = true;
		errorMessage = null;
		try {
			options = await session.client.workspaceOptions();
			types = await session.client.listInstitutionTypes();
			if (!hasWorkspace) {
				mode = options.can_create_foundation ? "FOUNDATION" : "INSTITUTION";
			}
			if (foundationId) {
				units = await session.client.listFoundationInstitutions(foundationId);
			} else {
				units = [];
			}
		} catch {
			// Tetap tampilkan dari konteks sesi bila endpoint daftar unit tidak dapat diakses.
		} finally {
			loading = false;
		}
	}

	onMount(() => {
		void load();
	});

	function resetForm() {
		code = "";
		name = "";
		category = "FORMAL";
		diniyahType = "MDT";
		parentInstitutionId = "";
		calendar = "MASEHI";
		subType = "";
		capabilities = [];
		npsn = "";
		nsm = "";
		nspp = "";
		nsmd = "";
		postrenToken = "";
		yayasanToken = "";
	}

	async function rotateToken() {
		if (!foundationId) return;
		errorMessage = null;
		notice = null;
		try {
			const res = await session.client.createFoundationIntegrationToken(
				foundationId,
				typeof window === "undefined" ? undefined : window.location.origin,
			);
			rotatedToken = res.token;
			notice = `Token integrasi Yayasan ${res.foundation_code} berhasil dirotasi. Token lama langsung tidak berlaku.`;
		} catch (err) {
			errorMessage = err instanceof PostrenApiError ? err.message : "Gagal merotasi token integrasi.";
		}
	}

	async function switchUnit(institutionId: string) {
		const target = session.availableContexts.find((c) => c.institution_id === institutionId);
		if (target) {
			await session.switchContext(target.id);
			await goto("/");
		}
	}

	async function handleSubmit(event: SubmitEvent) {
		event.preventDefault();
		errorMessage = null;
		notice = null;

		if (mode === "INSTITUTION" && category === "DINIYAH" && (diniyahType === "PDF" || diniyahType === "SPM") && !parentInstitutionId) {
			errorMessage = "PDF dan SPM wajib berada di bawah pondok pesantren induk.";
			return;
		}

		submitting = true;
		try {
			if (mode === "FOUNDATION") {
				const parsed = createFoundationSchema.safeParse({
					code: code.trim().toUpperCase(),
					name: name.trim(),
					postren_token: postrenToken.trim(),
				});
				if (!parsed.success) {
					errorMessage = parsed.error.issues[0]?.message ?? "Periksa kembali isian Yayasan.";
					return;
				}
				await session.client.createFoundation(parsed.data);
			} else {
				if (!underFoundation && !postrenToken.trim() && !yayasanToken.trim()) {
					errorMessage = "Isi token lisensi Postren atau token integrasi dari Yayasan.";
					return;
				}
				const parsed = createInstitutionSchema.safeParse({
					code: code.trim().toUpperCase(),
					name: name.trim(),
					category,
					sub_type: subType || undefined,
					capabilities,
					npsn: npsn.trim().toUpperCase() || undefined,
					nsm: nsm.trim().toUpperCase() || undefined,
					nspp: nspp.trim().toUpperCase() || undefined,
					nsmd: nsmd.trim().toUpperCase() || undefined,
					diniyah_type: category === "DINIYAH" ? diniyahType : undefined,
					parent_institution_id: category === "DINIYAH" && parentInstitutionId ? parentInstitutionId : undefined,
					calendar,
					postren_token: !underFoundation && tokenMode === "POSTREN" ? postrenToken.trim() : undefined,
					yayasan_token: !underFoundation && tokenMode === "YAYASAN" ? yayasanToken.trim() : undefined,
				});
				if (!parsed.success) {
					errorMessage = parsed.error.issues[0]?.message ?? "Periksa kembali isian lembaga.";
					return;
				}
				await session.client.createInstitution(parsed.data);
			}

			await session.hydrate();
			resetForm();
			adding = false;
			if (!hasWorkspace) {
				const newest = session.availableContexts[session.availableContexts.length - 1];
				if (newest) await session.switchContext(newest.id);
				await goto("/apps?setup=1");
				return;
			}
			notice = "Lembaga baru berhasil ditambahkan.";
			await load();
		} catch (err) {
			if (err instanceof PostrenApiError && err.status === 401) {
				session.logout();
				await goto("/login?sesi=habis");
				return;
			}
			errorMessage = err instanceof PostrenApiError ? err.message : "Gagal menyimpan ruang kerja.";
		} finally {
			submitting = false;
		}
	}
</script>

<svelte:head>
	<title>Profil ruang kerja &amp; unit · Postren</title>
</svelte:head>

{#snippet institutionFields()}
	<div class="grid gap-4 sm:grid-cols-2">
		<label class="block text-sm">
			<span class="mb-1 block font-medium text-slate-800">Kode unik</span>
			<input
				type="text"
				bind:value={code}
				placeholder={mode === "FOUNDATION" ? "YYS-ALHIKMAH" : "SMA-ALHIKMAH"}
				required
				class="min-h-11 w-full rounded-md border border-slate-300 px-3 text-sm uppercase"
			/>
		</label>
		<label class="block text-sm">
			<span class="mb-1 block font-medium text-slate-800">Nama resmi</span>
			<input
				type="text"
				bind:value={name}
				required
				placeholder={mode === "FOUNDATION" ? "Yayasan Pendidikan Al-Hikmah" : "SMA Al-Hikmah"}
				class="min-h-11 w-full rounded-md border border-slate-300 px-3 text-sm"
			/>
		</label>

		{#if mode === "INSTITUTION"}
			<label class="block text-sm">
				<span class="mb-1 block font-medium text-slate-800">Jenis lembaga</span>
				<select
					value={category}
					onchange={(e) => onCategoryChange((e.currentTarget as HTMLSelectElement).value as Category)}
					class="min-h-11 w-full rounded-md border border-slate-300 bg-white px-3 text-sm"
				>
					{#each CATEGORIES as c (c.value)}
						<option value={c.value}>{c.label}</option>
					{/each}
				</select>
			</label>

			<label class="block text-sm">
				<span class="mb-1 block font-medium text-slate-800">Kalender bulan &amp; tahun</span>
				<select bind:value={calendar} class="min-h-11 w-full rounded-md border border-slate-300 bg-white px-3 text-sm">
					<option value="MASEHI">Masehi</option>
					<option value="HIJRI">Hijriah</option>
				</select>
			</label>

			{#if category === "DINIYAH"}
				<label class="block text-sm">
					<span class="mb-1 block font-medium text-slate-800">Jenis pendidikan diniyah</span>
					<select bind:value={diniyahType} class="min-h-11 w-full rounded-md border border-slate-300 bg-white px-3 text-sm">
						{#each DINIYAH_TYPES as dt (dt.value)}
							<option value={dt.value}>{dt.label}</option>
						{/each}
					</select>
				</label>

				<label class="block text-sm">
					<span class="mb-1 block font-medium text-slate-800">
						Pondok pesantren induk {diniyahType === "PDF" || diniyahType === "SPM" ? "(wajib)" : "(opsional)"}
					</span>
					<select bind:value={parentInstitutionId} class="min-h-11 w-full rounded-md border border-slate-300 bg-white px-3 text-sm">
						<option value="">{diniyahType === "MDT" ? "Mandiri (tidak di pesantren)" : "Pilih pondok pesantren"}</option>
						{#each pesantrenUnits as p (p.id)}
							<option value={p.id}>{p.name}</option>
						{/each}
					</select>
				</label>
			{/if}

			<label class="block text-sm">
				<span class="mb-1 block font-medium text-slate-800">NPSN (opsional)</span>
				<input type="text" bind:value={npsn} placeholder="Sekolah formal" class="min-h-11 w-full rounded-md border border-slate-300 px-3 font-mono text-sm uppercase" />
			</label>
			<label class="block text-sm">
				<span class="mb-1 block font-medium text-slate-800">NSM (opsional)</span>
				<input type="text" bind:value={nsm} placeholder="Madrasah / PDF / SPM" class="min-h-11 w-full rounded-md border border-slate-300 px-3 font-mono text-sm uppercase" />
			</label>
			<label class="block text-sm">
				<span class="mb-1 block font-medium text-slate-800">NSPP (opsional)</span>
				<input type="text" bind:value={nspp} placeholder="Pondok pesantren" class="min-h-11 w-full rounded-md border border-slate-300 px-3 font-mono text-sm uppercase" />
			</label>
			<label class="block text-sm">
				<span class="mb-1 block font-medium text-slate-800">NSMD (opsional)</span>
				<input type="text" bind:value={nsmd} placeholder="Madrasah diniyah" class="min-h-11 w-full rounded-md border border-slate-300 px-3 font-mono text-sm uppercase" />
			</label>

			<label class="block text-sm">
				<span class="mb-1 block font-medium text-slate-800">Jenis lembaga</span>
				<select bind:value={subType} class="min-h-11 w-full rounded-md border border-slate-300 bg-white px-3 text-sm">
					<option value="">Pilih jenis (opsional)</option>
					{#each categoryTypes as t (t.code)}
						<option value={t.code}>{t.label}</option>
					{/each}
				</select>
			</label>

			<fieldset class="block text-sm sm:col-span-2">
				<legend class="mb-1 font-medium text-slate-800">Kapabilitas lembaga (opsional)</legend>
				<div class="grid gap-2 sm:grid-cols-2">
					{#each CAPABILITY_OPTIONS as c (c.value)}
						<label class="flex items-center gap-2">
							<input
								type="checkbox"
								value={c.value}
								bind:group={capabilities}
								class="size-4 accent-teal-700"
							/>
							{c.label}
						</label>
					{/each}
				</div>
				<p class="mt-1 text-xs text-slate-500">Menentukan modul yang ditawarkan (mis. asrama, PKL). Dapat diubah admin kemudian.</p>
			</fieldset>
		{/if}

		{#if mode === "FOUNDATION"}
			<label class="block text-sm sm:col-span-2">
				<span class="mb-1 block font-medium text-slate-800">Token lisensi dari Postren</span>
				<input type="text" bind:value={postrenToken} required placeholder="PSTR-XXXX-XXXX-XXXX" class="min-h-11 w-full rounded-md border border-slate-300 px-3 font-mono text-xs" />
			</label>
		{:else if !underFoundation}
			<fieldset class="space-y-2 sm:col-span-2">
				<legend class="text-sm font-medium text-slate-800">Token ruang kerja</legend>
				<div class="flex flex-wrap gap-4 text-sm">
					<label class="flex items-center gap-2">
						<input type="radio" bind:group={tokenMode} value="POSTREN" class="accent-teal-700" />
						Token lisensi Postren
					</label>
					<label class="flex items-center gap-2">
						<input type="radio" bind:group={tokenMode} value="YAYASAN" class="accent-teal-700" />
						Token integrasi dari Yayasan
					</label>
				</div>
				{#if tokenMode === "POSTREN"}
					<input type="text" bind:value={postrenToken} required placeholder="PSTR-XXXX-XXXX-XXXX" class="min-h-11 w-full rounded-md border border-slate-300 px-3 font-mono text-xs" />
				{:else}
					<input type="text" bind:value={yayasanToken} required placeholder="pyr_https://yayasan.or.id|..." class="min-h-11 w-full rounded-md border border-slate-300 px-3 font-mono text-xs" />
				{/if}
			</fieldset>
		{/if}
	</div>
	<div class="mt-3">
		<Banner tone="info">
			Istilah aplikasi otomatis menyesuaikan jenis lembaga ({getTerminology(category).student} · {getTerminology(category).teacher} · {getTerminology(category).group}).
		</Banner>
	</div>
{/snippet}

{#if hasWorkspace}
	<PageHeader
		title="Profil ruang kerja & unit"
		description="{session.activeContext?.workspace_name} · kelola struktur yayasan dan unit lembaga pendidikan."
		icon="building"
		crumbs={[{ label: "Admin", href: "/" }, { label: "Ruang kerja" }]}
	>
		{#snippet actions()}
			{#if underFoundation && canManage}
				<Button
					variant="primary"
					icon="plus"
					onclick={() => {
						mode = "INSTITUTION";
						errorMessage = null;
						adding = true;
					}}
				>
					Tambah lembaga
				</Button>
			{/if}
		{/snippet}
	</PageHeader>

	{#if notice}
		<div class="mb-4"><Banner tone="success">{notice}</Banner></div>
	{/if}
	{#if errorMessage && !adding}
		<div class="mb-4"><Banner tone="danger">{errorMessage}</Banner></div>
	{/if}

	<div class="mb-5 grid gap-4 lg:grid-cols-3">
		<section class="rounded-lg border border-slate-200 bg-white p-4 lg:col-span-2">
			<h2 class="text-sm font-semibold text-slate-900">
				{session.activeContext?.scope_type === "FOUNDATION" ? "Yayasan induk" : "Ruang kerja aktif"}
			</h2>
			<dl class="mt-3 grid gap-3 text-sm sm:grid-cols-2">
				<div>
					<dt class="text-xs text-slate-500">Nama ruang kerja</dt>
					<dd class="font-medium text-slate-900">{session.activeContext?.workspace_name}</dd>
				</div>
				<div>
					<dt class="text-xs text-slate-500">Bentuk &amp; peran aktif</dt>
					<dd class="text-slate-800">{session.activeContext?.scope_type} · {session.activeContext?.role_code}</dd>
				</div>
				<div>
					<dt class="text-xs text-slate-500">Modul terpasang</dt>
					<dd class="text-slate-800">{session.enabledModules.length} modul aktif</dd>
				</div>
				{#if session.activeContext?.scope_type === "FOUNDATION" && canManage}
					<div>
						<dt class="text-xs text-slate-500">Token integrasi lembaga</dt>
						<dd class="text-xs">
							<button type="button" class="font-medium text-teal-800 hover:underline" onclick={() => void rotateToken()}>
								Buat / rotasi token integrasi
							</button>
						</dd>
					</div>
				{/if}
			</dl>
			{#if rotatedToken}
				<code class="mt-3 block overflow-x-auto rounded bg-slate-50 px-3 py-2 font-mono text-xs text-slate-800">{rotatedToken}</code>
			{/if}
		</section>

		<section class="rounded-lg border border-slate-200 bg-white p-4">
			<h2 class="text-sm font-semibold text-slate-900">Aturan bentuk ruang kerja</h2>
			<ul class="mt-2 space-y-1.5 text-sm text-slate-700">
				<li class="flex gap-2">
					<Icon name="check" size={16} class="mt-0.5 shrink-0 text-emerald-600" />
					Satu instans berisi satu Yayasan <em>atau</em> satu lembaga mandiri.
				</li>
				<li class="flex gap-2">
					<Icon name="check" size={16} class="mt-0.5 shrink-0 text-emerald-600" />
					Yayasan boleh menambah lembaga tanpa batas (sekolah, pondok, PDF/MDT/SPM, LKP, PT).
				</li>
				<li class="flex gap-2">
					<Icon name="x" size={16} class="mt-0.5 shrink-0 text-rose-600" />
					PDF dan SPM wajib berinduk ke pondok pesantren.
				</li>
			</ul>
		</section>
	</div>

	{#if loading}
		<p class="py-10 text-center text-sm text-slate-500">Memuat daftar lembaga…</p>
	{:else if units.length > 0}
		<ul class="grid gap-3 md:grid-cols-2 xl:grid-cols-3">
			{#each units as u (u.id)}
				{@const terms = getTerminology(u.category)}
				{@const dt = diniyahLabel(u.diniyah_type)}
				{@const parent = u.parent_institution_id ? units.find((p) => p.id === u.parent_institution_id) : undefined}
				{@const isCurrent = session.activeContext?.institution_id === u.id}
				{@const canSwitch = session.availableContexts.some((c) => c.institution_id === u.id)}
				<li class="flex flex-col justify-between rounded-lg border border-slate-200 bg-white p-4">
					<div>
						<div class="flex items-start justify-between gap-2">
							<div class="min-w-0">
								<p class="font-semibold text-slate-900">{u.name}</p>
								<p class="text-xs text-slate-500">
									{u.code} · {u.category}{dt ? ` · ${dt}` : ""} · {u.calendar === "HIJRI" ? "Hijriah" : "Masehi"}
								</p>
								{#if parent}
									<p class="mt-0.5 text-xs text-teal-800">Induk: {parent.name}</p>
								{/if}
							</div>
							<StatusBadge value={isCurrent ? "ACTIVE" : "INSTALLED"} label={isCurrent ? "Sedang dibuka" : "Aktif"} />
						</div>
						<p class="mt-2 font-mono text-xs text-slate-600">{unitIdentifiersText(u)}</p>
						<p class="mt-2 text-xs text-slate-600">
							Istilah: {terms.student} · {terms.teacher} · {terms.group} · {terms.period}
						</p>
						<p class="mt-1 text-xs text-slate-500">
							Tata kelola: {u.governance_mode === "MANAGED" ? "dikelola yayasan" : u.governance_mode === "AFFILIATED" ? "afiliasi terverifikasi token" : "mandiri"}
						</p>
					</div>
					<div class="mt-3 flex flex-wrap gap-2 border-t border-slate-100 pt-3">
						{#if isCurrent}
							<Button size="sm" href="/apps" icon="box">Katalog modul</Button>
						{:else if canSwitch}
							<Button size="sm" variant="primary" icon="arrow-right" onclick={() => void switchUnit(u.id)}>
								Kelola lembaga ini
							</Button>
						{/if}
					</div>
				</li>
			{/each}
		</ul>
	{:else}
		<div class="rounded-lg border border-slate-200 bg-white p-6 text-sm text-slate-600">
			Anda memiliki {session.availableContexts.length} penugasan ruang kerja. Gunakan pemilih ruang kerja di bilah atas untuk berpindah lembaga.
		</div>
	{/if}

	<Dialog
		open={adding}
		title="Tambah lembaga di bawah Yayasan"
		description="Lembaga baru otomatis mewarisi lisensi Yayasan aktif."
		size="lg"
		onClose={() => (adding = false)}
	>
		{#if errorMessage}
			<div class="mb-3"><Banner tone="danger">{errorMessage}</Banner></div>
		{/if}
		<form id="add-unit-form" onsubmit={handleSubmit}>
			{@render institutionFields()}
		</form>
		{#snippet footer()}
			<Button onclick={() => (adding = false)}>Batal</Button>
			<Button type="submit" variant="primary" loading={submitting} onclick={() => (document.getElementById("add-unit-form") as HTMLFormElement | null)?.requestSubmit()}>
				Simpan lembaga
			</Button>
		{/snippet}
	</Dialog>
{:else}
	<div class="mx-auto max-w-2xl px-4 py-8">
		<section class="rounded-xl border border-slate-200 bg-white p-6">
			<h1 class="text-xl font-semibold text-slate-900">Buat ruang kerja pertama</h1>
			<p class="mt-1 text-sm text-slate-600">
				Satu instans berisi satu Yayasan induk (menaungi banyak lembaga) atau satu lembaga mandiri.
			</p>

			<div class="mt-4 grid grid-cols-2 gap-3" role="tablist" aria-label="Bentuk ruang kerja">
				<button
					type="button"
					role="tab"
					aria-selected={mode === "FOUNDATION"}
					disabled={options ? !options.can_create_foundation : false}
					onclick={() => (mode = "FOUNDATION")}
					class="flex min-h-12 items-center justify-center gap-2 rounded-lg border px-3 py-2 text-sm font-semibold disabled:opacity-50 {mode === 'FOUNDATION' ? 'border-teal-700 bg-teal-50 text-teal-900' : 'border-slate-300 bg-white text-slate-700'}"
				>
					<Icon name="building" size={17} /> Yayasan induk
				</button>
				<button
					type="button"
					role="tab"
					aria-selected={mode === "INSTITUTION"}
					disabled={options ? !options.can_create_standalone_institution : false}
					onclick={() => (mode = "INSTITUTION")}
					class="flex min-h-12 items-center justify-center gap-2 rounded-lg border px-3 py-2 text-sm font-semibold disabled:opacity-50 {mode === 'INSTITUTION' ? 'border-teal-700 bg-teal-50 text-teal-900' : 'border-slate-300 bg-white text-slate-700'}"
				>
					<Icon name="school" size={17} /> Lembaga mandiri
				</button>
			</div>

			{#if errorMessage}
				<div class="mt-4"><Banner tone="danger">{errorMessage}</Banner></div>
			{/if}

			<form onsubmit={handleSubmit} class="mt-5 space-y-4">
				{@render institutionFields()}
				<Button type="submit" variant="primary" full loading={submitting}>
					Buat &amp; lanjutkan ke katalog modul
				</Button>
			</form>
		</section>
	</div>
{/if}
