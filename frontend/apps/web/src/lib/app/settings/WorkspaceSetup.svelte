<script lang="ts">
import {
	EdutrenApiError,
	type InstitutionDto,
	type InstitutionTypeDto,
	type LicenseChildInstitution,
	type WorkspaceOptions,
} from "@edutren/api-client";
import { getTerminology } from "@edutren/i18n-terms";
import {
	createFoundationSchema,
	createInstitutionSchema,
} from "@edutren/schemas";
// K-53 P2-3: a component shared by two separate routes —
// `/setup/workspace` (wizard for creating the first workspace, `variant="wizard"`) and
// `/onboarding` (workspace & unit profile, `variant="profile"`).
import { onMount } from "svelte";
import { session } from "#lib";
import { homeCrumb } from "../shell/sessionNav";
import { goto } from "$app/navigation";
import { enumLabel } from "../../shared/core/labels";
import { canManageWorkspace, roleByCode } from "../../shared/core/permissions";
import Banner from "../../shared/ui/Banner.svelte";
import Button from "../../shared/ui/Button.svelte";
import Dialog from "../../shared/ui/Dialog.svelte";
import { controlClass, controlMonoClass } from "../../shared/ui/form/control";
import Icon from "../../shared/ui/Icon.svelte";
import Logo from "../../shared/ui/Logo.svelte";
import PageHeader from "../../shared/ui/PageHeader.svelte";
import StatusBadge from "../../shared/ui/StatusBadge.svelte";
import ThemeToggle from "../../shared/ui/ThemeToggle.svelte";
import { CAPABILITY_OPTIONS } from "./institutionCapabilities";
import {
	type DiniyahType,
	type InstitutionCategory,
	identityPayload,
	visibleIdentifiers,
} from "./institutionIdentity";
import SetupSteps from "./SetupSteps.svelte";
import { licenseErrorText, licenseTokenProblem } from "./setup";

let { variant }: { variant: "wizard" | "profile" } = $props();

const CATEGORIES: { value: InstitutionCategory; label: string }[] = [
	{
		value: "FORMAL",
		label: "Sekolah formal (PAUD/TK/SD/SMP/SMA/SMK/Madrasah)",
	},
	{ value: "PESANTREN", label: "Pondok pesantren" },
	{ value: "DINIYAH", label: "Pendidikan diniyah (PDF / MDT / SPM)" },
	{ value: "NON_FORMAL", label: "Kursus / non-formal (LKP/PKBM)" },
	{ value: "HIGHER_ED", label: "Perguruan tinggi / Ma'had Aly" },
];

const DINIYAH_TYPES = [
	{
		value: "PDF",
		label: "PDF · Pendidikan Diniyah Formal (wajib di pesantren)",
	},
	{ value: "MDT", label: "MDT · Madrasah Diniyah Takmiliyah" },
	{
		value: "SPM",
		label: "SPM · Satuan Pendidikan Mu'adalah (wajib di pesantren)",
	},
];

let options = $state<WorkspaceOptions | null>(null);
let units = $state<InstitutionDto[]>([]);
let unitCode = $state("");
let foundUnit = $state<LicenseChildInstitution | null>(null);
let lookupBusy = $state(false);
let lookupError = $state<string | null>(null);
let unitNotRegistered = $state(false);
let inspectBusy = $state(false);
let inspectNotice = $state<string | null>(null);
let loading = $state(true);
let adding = $state(false);
let mode = $state<"INSTITUTION" | "FOUNDATION">("INSTITUTION");
let submitting = $state(false);
let errorMessage = $state<string | null>(null);
let notice = $state<string | null>(null);

let code = $state("");
let name = $state("");
let category = $state<InstitutionCategory>("FORMAL");
let diniyahType = $state<DiniyahType>("MDT");
let parentInstitutionId = $state("");
let calendar = $state<"MASEHI" | "HIJRI">("MASEHI");
let subType = $state("");
let capabilities = $state<string[]>([]);
let types = $state<InstitutionTypeDto[]>([]);
let typeLoadFailed = $state(false);
let regNumber = $state("");
let npsn = $state("");
let nsm = $state("");
let nspp = $state("");
let nsmd = $state("");
let edutrenToken = $state("");
let licenseIsDev = $state(false);
let workspaceIsDev = $state(false);
let useDummyData = $state(false);
let seedingDummy = $state(false);

const hasWorkspace = $derived(Boolean(session.activeContext));
const foundationId = $derived(session.activeContext?.foundation_id ?? null);
const underFoundation = $derived(Boolean(foundationId));
const canManage = $derived(
	canManageWorkspace({
		isSuperadmin: session.isSuperadmin,
		roleCode: session.activeContext?.role_code,
		permissions: session.permissions,
	}),
);
// Raw values (`FOUNDATION`, `FOUNDATION_ADMIN`) are not read by users; the workspace
// profile shows the same terms and role labels as the sidebar.
const scopeLabel = $derived(
	session.activeContext?.scope_type === "FOUNDATION"
		? "Yayasan"
		: session.activeContext?.scope_type === "INSTITUTION"
			? "Lembaga"
			: "—",
);
const activeRoleLabel = $derived(
	session.activeContext
		? roleByCode(session.activeContext.role_code).label
		: "—",
);
const pesantrenUnits = $derived(
	units.filter((u) => u.category === "PESANTREN"),
);
const categoryTypes = $derived(types.filter((t) => t.category === category));
const identifiers = $derived(
	visibleIdentifiers({ category, subType, diniyahType }),
);
const consoleRegisterUrl = $derived(
	options?.license_console_url
		? `${options.license_console_url.replace(/\/$/, "")}/register`
		: null,
);
// With signed licenses the dashboard holds the institution data, so its unique code is enough.
const byUniqueCode = $derived(
	underFoundation && options?.institution_by_code === true,
);
const showDummyChoice = $derived(
	licenseIsDev ||
		(variant === "profile" &&
			underFoundation &&
			workspaceIsDev &&
			mode === "INSTITUTION"),
);
const consoleInstitutionUrl = $derived(
	options?.license_console_url
		? `${options.license_console_url.replace(/\/$/, "")}/institution`
		: null,
);

function mapLevelToCategory(level?: string | null): InstitutionCategory {
	const value = (level ?? "").toLowerCase();
	if (value.includes("pesantren") || value === "pp") return "PESANTREN";
	if (value.includes("diniyah") || value === "pdf" || value === "mdt" || value === "spm") return "DINIYAH";
	if (value.includes("pt") || value.includes("kampus") || value.includes("higher") || value.includes("univ") || value.includes("mahad")) return "HIGHER_ED";
	if (value.includes("lkp") || value.includes("pkbm") || value.includes("kursus") || value.includes("non_formal")) return "NON_FORMAL";
	return "FORMAL";
}

function applyRegistrationNumber(numberKind?: string | null, registrationNumber?: string | null) {
	if (!registrationNumber) return;
	const kind = (numberKind ?? "").toLowerCase();
	if (kind === "nsm") nsm = registrationNumber;
	else if (kind === "nspp") nspp = registrationNumber;
	else if (kind === "nsmd") nsmd = registrationNumber;
	else if (kind === "pt_code") regNumber = registrationNumber;
	else npsn = registrationNumber;
}

function clearFoundUnit() {
	foundUnit = null;
	lookupError = null;
	unitNotRegistered = false;
}

/** Asks the Edutren dashboard for the institution with this unique code. */
async function lookupUnit() {
	clearFoundUnit();
	errorMessage = null;
	const wanted = unitCode.trim().toUpperCase();
	if (!/^[A-Z0-9_-]{2,32}$/.test(wanted)) {
		lookupError =
			"Kode unik berisi 2-32 karakter: huruf, angka, tanda - atau _.";
		return;
	}
	unitCode = wanted;
	lookupBusy = true;
	try {
		const list = await session.client.listFoundationLicenseInstitutions();
		const item = list.find((u) => u.code?.trim().toUpperCase() === wanted);
		if (!item) {
			unitNotRegistered = true;
			lookupError = `Kode ${wanted} tidak ditemukan di bawah yayasan Anda.`;
		} else if (item.added) {
			lookupError = `${item.name} sudah ditambahkan di aplikasi ini.`;
		} else {
			applyRegisteredUnit(item, wanted);
		}
	} catch (err) {
		lookupError =
			err instanceof EdutrenApiError
				? licenseErrorText(err.body.code, err.message)
				: "Kode belum bisa diperiksa ke dashboard Edutren. Coba lagi.";
	} finally {
		lookupBusy = false;
	}
}

function applyRegisteredUnit(item: LicenseChildInstitution, wanted: string) {
	code = wanted;
	name = item.name;
	onCategoryChange(item.category);
	subType = item.sub_type ?? "";
	regNumber = "";
	npsn = "";
	nsm = "";
	nspp = "";
	nsmd = "";
	applyRegistrationNumber(item.number_kind, item.registration_number);
	foundUnit = item;
}

const foundUnitDetails = $derived.by(() => {
	const unit = foundUnit;
	if (!unit) return [];
	const type = types.find((t) => t.code === unit.sub_type)?.label;
	const numberLabel: Record<string, string> = {
		nsm: "NSM",
		nspp: "NSPP",
		pt_code: "Kode PT",
	};
	return [
		{ label: "Jenis", value: type ?? enumLabel(unit.category) },
		{
			label: numberLabel[unit.number_kind ?? ""] ?? "NPSN",
			value: unit.registration_number || "Belum diisi di dashboard",
		},
		{
			label: "Alamat",
			value:
				[unit.address, unit.regency, unit.province].filter(Boolean).join(", ") ||
				"Belum diisi di dashboard",
		},
	];
});

async function fetchFromLicense() {
	errorMessage = null;
	inspectNotice = null;
	const problem = licenseTokenProblem(
		edutrenToken,
		options?.license_signed === true,
	);
	if (problem) {
		errorMessage = problem;
		return;
	}
	inspectBusy = true;
	try {
		const entity = await session.client.inspectLicense(edutrenToken.trim());
		if (entity.kind === "foundation" && options?.can_create_foundation) {
			mode = "FOUNDATION";
		} else if (entity.kind === "institution" && options?.can_create_standalone_institution) {
			mode = "INSTITUTION";
		}
		if (entity.code) code = entity.code.toUpperCase();
		if (entity.name) name = entity.name;
		if (entity.kind === "institution") {
			onCategoryChange(mapLevelToCategory(entity.level));
			applyRegistrationNumber(entity.number_kind, entity.registration_number);
		}
		licenseIsDev = Boolean(entity.development);
		if (!licenseIsDev) {
			useDummyData = false;
		}
		inspectNotice = licenseIsDev
			? `Data "${entity.name}" berhasil diambil dari layanan lisensi Edutren (mode pengembangan). Pilih di bawah apakah ingin mengisi data dummy contoh.`
			: `Data "${entity.name}" berhasil diambil otomatis dari layanan lisensi Edutren.`;
	} catch (err) {
		licenseIsDev = false;
		useDummyData = false;
		errorMessage =
			err instanceof EdutrenApiError
				? licenseErrorText(err.body.code, err.message)
				: "Gagal mengambil data dari token lisensi.";
	} finally {
		inspectBusy = false;
	}
}

function onCategoryChange(next: InstitutionCategory) {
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

// K-53 P2-3: a route in the wrong context is redirected to its counterpart.
async function redirectIfWrongVariant(): Promise<boolean> {
	if (variant === "wizard" && hasWorkspace) {
		await goto("/onboarding", { replaceState: true });
		return true;
	}
	if (variant === "profile" && !hasWorkspace) {
		await goto("/setup/workspace", { replaceState: true });
		return true;
	}
	return false;
}

async function load() {
	loading = true;
	errorMessage = null;
	try {
		options = await session.client.workspaceOptions();
		if (!hasWorkspace) {
			mode = options.can_create_foundation ? "FOUNDATION" : "INSTITUTION";
		}
		units = foundationId
			? await session.client.listFoundationInstitutions(foundationId)
			: [];
		if (variant === "profile" && hasWorkspace && canManage) {
			const status = await session.client.licenseStatus().catch(() => null);
			workspaceIsDev = Boolean(status?.licenses.some((l) => l.development));
		} else {
			workspaceIsDev = false;
		}
	} catch {
		// Still show from the session context when the unit list endpoint cannot be reached.
	}
	try {
		types = await session.client.listInstitutionTypes();
		typeLoadFailed = false;
	} catch {
		// The category can still be picked; only the institution form is not known yet.
		types = [];
		typeLoadFailed = true;
	} finally {
		loading = false;
	}
}

onMount(() => {
	void (async () => {
		if (await redirectIfWrongVariant()) return;
		await load();
	})();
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
	regNumber = "";
	npsn = "";
	nsm = "";
	nspp = "";
	nsmd = "";
	edutrenToken = "";
	licenseIsDev = false;
	useDummyData = false;
	inspectNotice = null;
	unitCode = "";
	clearFoundUnit();
}

function onLicenseTokenInput() {
	licenseIsDev = false;
	useDummyData = false;
	inspectNotice = null;
}

function closeAddDialog() {
	adding = false;
	resetForm();
	errorMessage = null;
}

async function handleSeedDummy() {
	errorMessage = null;
	notice = null;
	seedingDummy = true;
	try {
		const summary = await session.client.seedDummyData();
		await session.hydrate();
		notice = `Data dummy diterapkan: ${summary.modules_enabled} modul aktif, ${summary.number_formats} format penomoran, ${summary.persons} profil, ${summary.employees} pegawai, ${summary.students} peserta didik, ${summary.academic_periods} periode akademik.`;
	} catch (err) {
		errorMessage =
			err instanceof EdutrenApiError
				? licenseErrorText(err.body.code, err.message)
				: "Gagal mengisi data dummy.";
	} finally {
		seedingDummy = false;
	}
}

async function switchUnit(institutionId: string) {
	const target = session.availableContexts.find(
		(c) => c.institution_id === institutionId,
	);
	if (target) {
		await session.switchContext(target.id);
		await goto("/");
	}
}

async function handleSubmit(event: SubmitEvent) {
	event.preventDefault();
	errorMessage = null;
	notice = null;

	if (byUniqueCode && !foundUnit) {
		await lookupUnit();
		return;
	}

	if (
		mode === "INSTITUTION" &&
		category === "DINIYAH" &&
		(diniyahType === "PDF" || diniyahType === "SPM") &&
		!parentInstitutionId
	) {
		errorMessage = "PDF dan SPM wajib berada di bawah pondok pesantren induk.";
		return;
	}
	// The license token's shape is checked first so we do not send garbage
	// to the server; legacy mode (no public key) only needs at least 8 characters.
	if (mode === "FOUNDATION" || !underFoundation) {
		const problem = licenseTokenProblem(
			edutrenToken,
			options?.license_signed === true,
		);
		if (problem) {
			errorMessage = problem;
			return;
		}
	}

	submitting = true;
	try {
		if (mode === "FOUNDATION") {
			const parsed = createFoundationSchema.safeParse({
				code: code.trim().toUpperCase(),
				name: name.trim(),
				edutren_token: edutrenToken.trim(),
				use_dummy_data: showDummyChoice ? useDummyData : undefined,
			});
			if (!parsed.success) {
				errorMessage =
					parsed.error.issues[0]?.message ?? "Periksa kembali isian Yayasan.";
				return;
			}
			await session.client.createFoundation(parsed.data);
		} else {
			const parsed = createInstitutionSchema.safeParse({
				code: code.trim().toUpperCase(),
				name: name.trim(),
				category,
				sub_type: subType || undefined,
				capabilities,
				reg_number: regNumber || undefined,
				...identityPayload(
					{ category, subType, diniyahType },
					{ npsn, nsm, nspp, nsmd },
				),
				diniyah_type: category === "DINIYAH" ? diniyahType : undefined,
				parent_institution_id:
					category === "DINIYAH" && parentInstitutionId
						? parentInstitutionId
						: undefined,
				calendar,
				edutren_token: underFoundation ? undefined : edutrenToken.trim(),
				use_dummy_data: showDummyChoice ? useDummyData : undefined,
			});
			if (!parsed.success) {
				errorMessage =
					parsed.error.issues[0]?.message ?? "Periksa kembali isian lembaga.";
				return;
			}
			await session.client.createInstitution(parsed.data);
		}

		const wasEmpty = !hasWorkspace;
		await session.hydrate();
		resetForm();
		adding = false;
		if (wasEmpty) {
			const newest =
				session.availableContexts[session.availableContexts.length - 1];
			if (newest) await session.switchContext(newest.id);
			await goto("/apps?setup=1");
			return;
		}
		notice =
			"Lembaga baru berhasil ditambahkan. Modul mengikuti Yayasan sesuai jenis lembaga.";
		await load();
	} catch (err) {
		if (err instanceof EdutrenApiError && err.status === 401) {
			await session.logout();
			await goto("/login?sesi=habis");
			return;
		}
		errorMessage =
			err instanceof EdutrenApiError
				? licenseErrorText(err.body.code, err.message)
				: "Gagal menyimpan ruang kerja.";
	} finally {
		submitting = false;
	}
}
</script>

<svelte:head>
	<title>{variant === "wizard" ? "Buat ruang kerja" : "Profil ruang kerja &amp; unit"} · Edutren</title>
</svelte:head>

{#snippet typeFields()}
	<label class="block text-sm">
		<span class="mb-1 block font-medium text-slate-800">Jenis lembaga</span>
		<select
			value={category}
			onchange={(e) => onCategoryChange((e.currentTarget as HTMLSelectElement).value as InstitutionCategory)}
			class={controlClass}
		>
			{#each CATEGORIES as c (c.value)}
				<option value={c.value}>{c.label}</option>
			{/each}
		</select>
	</label>

	{#if typeLoadFailed}
		<p class="text-xs text-amber-700 sm:col-span-2">
			Daftar bentuk lembaga belum dapat dimuat. Kategori tetap dapat dipilih dan bentuk lembaga dapat dilengkapi kemudian.
		</p>
	{/if}

	{#if categoryTypes.length > 0}
		<label class="block text-sm">
			<span class="mb-1 block font-medium text-slate-800">
				Bentuk lembaga <span class="font-normal text-slate-500">(opsional)</span>
			</span>
			<select bind:value={subType} class={controlClass}>
				<option value="">Pilih bentuk lembaga</option>
				{#each categoryTypes as t (t.code)}
					<option value={t.code}>{t.label}</option>
				{/each}
			</select>
		</label>
	{/if}

	{#if category === "DINIYAH"}
		<label class="block text-sm">
			<span class="mb-1 block font-medium text-slate-800">Jenis pendidikan diniyah</span>
			<select bind:value={diniyahType} class={controlClass}>
				{#each DINIYAH_TYPES as dt (dt.value)}
					<option value={dt.value}>{dt.label}</option>
				{/each}
			</select>
		</label>

		<label class="block text-sm">
			<span class="mb-1 block font-medium text-slate-800">
				Pondok pesantren induk {diniyahType === "PDF" || diniyahType === "SPM" ? "(wajib)" : "(opsional)"}
			</span>
			<select bind:value={parentInstitutionId} class={controlClass}>
				<option value="">{diniyahType === "MDT" ? "Mandiri (tidak di pesantren)" : "Pilih pondok pesantren"}</option>
				{#each pesantrenUnits as p (p.id)}
					<option value={p.id}>{p.name}</option>
				{/each}
			</select>
		</label>
	{/if}

	{#each identifiers as field (field.key)}
		<label class="block text-sm">
			<span class="mb-1 block font-medium text-slate-800">
				{field.label} <span class="font-normal text-slate-500">(opsional)</span>
			</span>
			{#if field.key === "npsn"}
				<input type="text" bind:value={npsn} placeholder={field.placeholder} class={controlMonoClass} />
			{:else if field.key === "nsm"}
				<input type="text" bind:value={nsm} placeholder={field.placeholder} class={controlMonoClass} />
			{:else if field.key === "nspp"}
				<input type="text" bind:value={nspp} placeholder={field.placeholder} class={controlMonoClass} />
			{:else}
				<input type="text" bind:value={nsmd} placeholder={field.placeholder} class={controlMonoClass} />
			{/if}
		</label>
	{/each}

	<label class="block text-sm">
		<span class="mb-1 block font-medium text-slate-800">Kalender bulan &amp; tahun</span>
		<select bind:value={calendar} class={controlClass}>
			<option value="MASEHI">Masehi</option>
			<option value="HIJRI">Hijriah</option>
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
{/snippet}

{#snippet dummyChoice()}
	{#if showDummyChoice}
		<fieldset class="space-y-2 rounded-lg border border-amber-200 bg-amber-50/70 p-3 text-sm sm:col-span-2">
			<legend class="px-1 text-xs font-semibold text-amber-900">
				Lisensi mode pengembangan terdeteksi: data awal
			</legend>
			<div class="grid gap-2 sm:grid-cols-2">
				<label class="flex cursor-pointer items-start gap-2.5 rounded-md border p-2.5 {useDummyData ? 'border-teal-700 bg-white' : 'border-slate-200 bg-white/80'}">
					<input
						type="radio"
						name="dev-dummy-data"
						checked={useDummyData}
						onchange={() => (useDummyData = true)}
						class="mt-0.5 size-4 accent-teal-700"
					/>
					<span>
						<span class="block font-medium text-slate-900">Gunakan data dummy contoh</span>
						<span class="block text-xs text-slate-600">Aktifkan modul awal, format penomoran, profil contoh, pegawai, dan peserta didik.</span>
					</span>
				</label>
				<label class="flex cursor-pointer items-start gap-2.5 rounded-md border p-2.5 {!useDummyData ? 'border-teal-700 bg-white' : 'border-slate-200 bg-white/80'}">
					<input
						type="radio"
						name="dev-dummy-data"
						checked={!useDummyData}
						onchange={() => (useDummyData = false)}
						class="mt-0.5 size-4 accent-teal-700"
					/>
					<span>
						<span class="block font-medium text-slate-900">Mulai kosong</span>
						<span class="block text-xs text-slate-600">Buat ruang kerja bersih tanpa data contoh. Data dummy dapat diisi nanti dari halaman ini.</span>
					</span>
				</label>
			</div>
		</fieldset>
	{/if}
{/snippet}

{#snippet institutionFields()}
	<div class="grid gap-4 sm:grid-cols-2">
		<label class="block text-sm">
			<span class="mb-1 block font-medium text-slate-800">Kode unik</span>
			<input
				type="text"
				bind:value={code}
				placeholder={mode === "FOUNDATION" ? "YYS-ALHIKMAH" : "SMA-ALHIKMAH"}
				required
			 class={controlClass}
			/>
		</label>
		<label class="block text-sm">
			<span class="mb-1 block font-medium text-slate-800">Nama resmi</span>
			<input
				type="text"
				bind:value={name}
				required
				placeholder={mode === "FOUNDATION" ? "Yayasan Pendidikan Al-Hikmah" : "SMA Al-Hikmah"}
			 class={controlClass}
			/>
		</label>

		{#if mode === "INSTITUTION"}
			{@render typeFields()}
		{/if}

		{#if mode === "FOUNDATION"}
			<div class="space-y-2 sm:col-span-2">
				<label class="block text-sm">
					<span class="mb-1 block font-medium text-slate-800">Token lisensi dari Edutren</span>
					<input
						type="text"
						bind:value={edutrenToken}
						oninput={onLicenseTokenInput}
						required
						autocomplete="off"
						spellcheck="false"
						placeholder="v4.public.… (salin dari dashboard Edutren)"
						class={controlMonoClass}
					/>
				</label>
				<div class="flex flex-wrap items-center gap-2">
					<Button
						size="sm"
						variant="secondary"
						icon="refresh"
						loading={inspectBusy}
						onclick={() => void fetchFromLicense()}
					>
						Ambil data dari lisensi
					</Button>
					{#if consoleRegisterUrl}
						<a
							href={consoleRegisterUrl}
							target="_blank"
							rel="noopener noreferrer"
							class="text-xs font-medium text-teal-800 hover:underline"
						>
							Dapatkan token di dashboard Edutren
						</a>
					{/if}
				</div>
				{#if inspectNotice}
					<p class="text-xs font-medium text-teal-800">{inspectNotice}</p>
				{/if}
			</div>
		{:else if !underFoundation}
			<div class="space-y-2 sm:col-span-2">
				<label for="ws-license-token" class="text-sm font-medium text-slate-800">Token lisensi Edutren</label>
				<input
					id="ws-license-token"
					type="text"
					bind:value={edutrenToken}
					oninput={onLicenseTokenInput}
					required
					autocomplete="off"
					spellcheck="false"
					placeholder="v4.public.… (salin dari dashboard Edutren)"
					class={controlMonoClass}
				/>
				<div class="flex flex-wrap items-center gap-2">
					<Button
						size="sm"
						variant="secondary"
						icon="refresh"
						loading={inspectBusy}
						onclick={() => void fetchFromLicense()}
					>
						Ambil data dari lisensi
					</Button>
					{#if consoleRegisterUrl}
						<a
							href={consoleRegisterUrl}
							target="_blank"
							rel="noopener noreferrer"
							class="text-xs font-medium text-teal-800 hover:underline"
						>
							Dapatkan token gratis di dashboard Edutren
						</a>
					{/if}
				</div>
				{#if inspectNotice}
					<p class="text-xs font-medium text-teal-800">{inspectNotice}</p>
				{/if}
			</div>
		{/if}
		{@render dummyChoice()}
	</div>
	<div class="mt-3">
		<Banner tone="info">
			Istilah aplikasi otomatis menyesuaikan jenis lembaga ({getTerminology(category).student} · {getTerminology(category).teacher} · {getTerminology(category).group}).
		</Banner>
	</div>
{/snippet}

{#if variant === "profile" && hasWorkspace}
	<PageHeader
		title="Profil ruang kerja & unit"
		description="{session.activeContext?.workspace_name} · kelola struktur yayasan dan unit lembaga pendidikan."
		icon="building"
		crumbs={[homeCrumb(), { label: "Ruang kerja" }]}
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
	{#if workspaceIsDev && canManage}
		<div class="mb-4">
			<Banner tone="warning" title="Lisensi mode pengembangan aktif">
				<div class="flex flex-wrap items-center justify-between gap-3">
					<p class="text-xs text-amber-900">
						Anda dapat mengisi ruang kerja ini dengan data dummy contoh (modul awal, format penomoran, profil, pegawai, peserta didik, dan periode akademik). Aman dijalankan ulang tanpa duplikasi.
					</p>
					<Button
						size="sm"
						variant="secondary"
						icon="database"
						loading={seedingDummy}
						onclick={() => void handleSeedDummy()}
					>
						Isi data dummy contoh
					</Button>
				</div>
			</Banner>
		</div>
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
					<dd class="text-slate-800">{scopeLabel} · {activeRoleLabel}</dd>
				</div>
				<div>
					<dt class="text-xs text-slate-500">Modul terpasang</dt>
					<dd class="text-slate-800">{session.enabledModules.length} modul aktif</dd>
				</div>
			</dl>
		</section>

		<section class="rounded-lg border border-slate-200 bg-white p-4">
			<h2 class="text-sm font-semibold text-slate-900">Aturan bentuk ruang kerja</h2>
			<ul class="mt-2 space-y-1.5 text-sm text-slate-700">
				<li class="flex gap-2">
					<Icon name="check" size={16} class="mt-0.5 shrink-0 text-emerald-600" />
					<span>Satu instans berisi satu Yayasan <em>atau</em> satu lembaga mandiri.</span>
				</li>
				<li class="flex gap-2">
					<Icon name="check" size={16} class="mt-0.5 shrink-0 text-emerald-600" />
					<span>Yayasan boleh menambah lembaga tanpa batas (sekolah, pondok, PDF/MDT/SPM, LKP, PT).</span>
				</li>
				<li class="flex gap-2">
					<Icon name="x" size={16} class="mt-0.5 shrink-0 text-rose-600" />
					<span>PDF dan SPM wajib berinduk ke pondok pesantren.</span>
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
									{u.code} · {enumLabel(u.category)}{dt ? ` · ${dt}` : ""} · {u.calendar === "HIJRI" ? "Hijriah" : "Masehi"}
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
							Tata kelola: {u.governance_mode === "MANAGED" ? "dikelola yayasan" : "mandiri"}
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
		description={byUniqueCode
			? "Masukkan kode unik lembaga dari dashboard Edutren. Data lembaga diambil otomatis."
			: "Isi data lembaga yang akan dikelola yayasan."}
		size={byUniqueCode ? "md" : "lg"}
		onClose={closeAddDialog}
	>
		{#if errorMessage}
			<div class="mb-3"><Banner tone="danger">{errorMessage}</Banner></div>
		{/if}
		<form id="add-unit-form" onsubmit={handleSubmit} class="space-y-4">
			{#if byUniqueCode}
				<div>
					<label for="unit-code" class="mb-1 block text-sm font-medium text-slate-800">Kode unik lembaga</label>
					<div class="flex gap-2">
						<input
							id="unit-code"
							type="text"
							bind:value={unitCode}
							oninput={clearFoundUnit}
							required
							maxlength={32}
							autocomplete="off"
							autocapitalize="characters"
							spellcheck="false"
							placeholder="SMP-ALHIKMAH-01"
							aria-invalid={lookupError ? true : undefined}
							aria-describedby="unit-code-help"
							class="{controlMonoClass} min-w-0 flex-1 uppercase"
						/>
						<Button variant="secondary" loading={lookupBusy} onclick={() => void lookupUnit()}>Periksa</Button>
					</div>
					<div id="unit-code-help" aria-live="polite" class="mt-1.5 text-xs">
						{#if lookupError}
							<p class="font-medium text-rose-700">{lookupError}</p>
							{#if unitNotRegistered}
								<p class="mt-1 text-slate-600">
									{workspaceIsDev
										? "Lisensi ini mode pengembangan. Minta admin Edutren menambahkan lembaga uji pada lisensinya."
										: "Periksa kembali kodenya, atau daftarkan lembaga di dashboard."}
									{#if consoleInstitutionUrl && !workspaceIsDev}
										<a href={consoleInstitutionUrl} target="_blank" rel="noopener noreferrer" class="font-semibold text-teal-800 underline">Buka dashboard Edutren</a>
									{/if}
								</p>
							{/if}
						{:else if !foundUnit}
							<p class="text-slate-500">Kode ada di menu Lembaga pada dashboard Edutren.</p>
						{/if}
					</div>
				</div>

				{#if foundUnit}
					<section class="rounded-lg border border-teal-200 bg-teal-50/50 p-4" aria-label="Data lembaga dari dashboard">
						<p class="font-semibold text-slate-900">{foundUnit.name}</p>
						<dl class="mt-2 grid gap-x-4 gap-y-1.5 text-sm sm:grid-cols-[auto_1fr]">
							{#each foundUnitDetails as item (item.label)}
								<dt class="text-slate-500">{item.label}</dt>
								<dd class="text-slate-800">{item.value}</dd>
							{/each}
						</dl>
						<p class="mt-2 text-xs text-slate-500">Ada yang keliru? Perbaiki di dashboard Edutren, lalu periksa lagi kodenya.</p>
					</section>
					{@render dummyChoice()}
					<details open={category === "DINIYAH"} class="rounded-lg border border-slate-200 p-3">
						<summary class="cursor-pointer text-sm font-medium text-slate-800">Pengaturan lain (opsional)</summary>
						<div class="mt-3 grid gap-4 sm:grid-cols-2">
							{@render typeFields()}
						</div>
					</details>
				{/if}
			{:else}
				{@render institutionFields()}
			{/if}
		</form>
		{#snippet footer()}
			<Button onclick={closeAddDialog}>Batal</Button>
			<Button type="submit" variant="primary" loading={submitting} disabled={byUniqueCode && !foundUnit} onclick={() => (document.getElementById("add-unit-form") as HTMLFormElement | null)?.requestSubmit()}>
				Simpan lembaga
			</Button>
		{/snippet}
	</Dialog>
{:else if variant === "wizard" && !hasWorkspace}
	<div class="mx-auto max-w-2xl px-4 py-8">
		<div class="flex items-center justify-between gap-2"><a href="/" class="inline-flex shrink-0 items-center" aria-label="Edutren, beranda"><Logo class="h-9 w-auto" /></a><ThemeToggle /></div>
		<div class="mt-6">
			<SetupSteps current={2} />
		</div>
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
