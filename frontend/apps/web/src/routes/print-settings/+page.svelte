<script lang="ts">
// Letterhead and print settings: one profile for every printed administrative
// document (letters, report cards, ID cards, certificates, receipts), with optional
// per-document overrides. Saved through `PUT /api/v1/settings/print_profile`.
import { onMount } from "svelte";
import { session } from "#lib";
import { gotoLogin } from "../../lib/app/shell/navigation";
import { rememberPrintProfile, loadEditableProfile } from "../../lib/print/loadProfile";
import PrintSheet from "../../lib/print/PrintSheet.svelte";
import {
	DOCUMENT_KINDS,
	type DocumentKind,
	FONTS,
	type FontKey,
	LINE_SIZES,
	type LayoutOverride,
	type LineSize,
	logoProblem,
	longDate,
	MAX_HEADER_IMAGE_BYTES,
	MAX_LINES,
	PAPERS,
	type PaperCode,
	type PrintProfile,
	profileForSave,
	profileProblem,
	RULES,
	type RuleStyle,
	defaultProfile,
	resolveLayout,
} from "../../lib/print/profile";
import {
	controlClass,
	fieldLabelClass,
	fieldLabelTextClass,
} from "../../lib/shared/ui/form/control";
import Banner from "../../lib/shared/ui/Banner.svelte";
import Button from "../../lib/shared/ui/Button.svelte";
import { confirmDialog } from "../../lib/shared/ui/confirm.svelte";
import Icon from "../../lib/shared/ui/Icon.svelte";
import PageHeader from "../../lib/shared/ui/PageHeader.svelte";
import Tabs from "../../lib/shared/ui/Tabs.svelte";

let profile = $state<PrintProfile>(defaultProfile());
let savedJson = $state("");
let loading = $state(true);
let saving = $state(false);
let error = $state<string | null>(null);
let notice = $state<string | null>(null);
let tab = $state<"base" | DocumentKind>("base");
let previewKind = $state<DocumentKind>("letters");

interface SavedLetterhead {
	id: string;
	name: string;
	mode: "MANUAL" | "IMAGE";
	config_json: PrintProfile["letterhead"];
	is_default: boolean;
}
let letterheads = $state<SavedLetterhead[]>([]);
let newLhName = $state("");

const canManage = $derived(
	session.isSuperadmin ||
		session.permissions.length === 0 ||
		session.permissions.includes("MANAGE"),
);
const dirty = $derived(JSON.stringify(profileForSave(profile)) !== savedJson);
const problem = $derived(profileProblem(profile));
const layout = $derived(resolveLayout(profile, tab === "base" ? previewKind : tab));
const override = $derived(tab === "base" ? null : (profile.overrides?.[tab] ?? {}));

onMount(async () => {
	if (!session.hasSession()) {
		await gotoLogin();
		return;
	}
	try {
		const [loaded, lhs] = await Promise.all([
			loadEditableProfile(true),
			session.client.api<SavedLetterhead[]>("/letters/letterheads").catch(() => [] as SavedLetterhead[]),
		]);
		profile = structuredClone(loaded);
		letterheads = lhs ?? [];
		savedJson = JSON.stringify(profileForSave(profile));
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal memuat pengaturan cetak.";
	} finally {
		loading = false;
	}
});

async function save() {
	if (problem) {
		error = problem;
		return;
	}
	saving = true;
	error = null;
	notice = null;
	try {
		const value = profileForSave(profile);
		await session.client.putSetting("print_profile", value);
		savedJson = JSON.stringify(value);
		rememberPrintProfile(structuredClone(value));
		notice = "Pengaturan cetak tersimpan. Surat, rapor, dan kartu berikutnya memakai kop dan ukuran ini.";
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal menyimpan pengaturan cetak.";
	} finally {
		saving = false;
	}
}

function resetToDefault() {
	profile = defaultProfile(session.activeContext?.workspace_name ?? "");
}

function setOverride<K extends keyof LayoutOverride>(key: K, value: LayoutOverride[K] | undefined) {
	if (tab === "base") return;
	const overrides = { ...(profile.overrides ?? {}) };
	const next: LayoutOverride = { ...(overrides[tab] ?? {}) };
	if (value === undefined) delete next[key];
	else next[key] = value;
	overrides[tab] = next;
	profile.overrides = overrides;
}

function addLine() {
	if (profile.letterhead.lines.length >= MAX_LINES) return;
	profile.letterhead.lines = [...profile.letterhead.lines, { text: "", size: "md", bold: false }];
}

function removeLine(index: number) {
	profile.letterhead.lines = profile.letterhead.lines.filter((_, i) => i !== index);
}

function moveLine(index: number, delta: number) {
	const lines = [...profile.letterhead.lines];
	const target = index + delta;
	if (target < 0 || target >= lines.length) return;
	[lines[index], lines[target]] = [lines[target], lines[index]];
	profile.letterhead.lines = lines;
}

function pickLogo(side: "logo" | "logo_right" | "header_image", event: Event) {
	const input = event.currentTarget as HTMLInputElement;
	const file = input.files?.[0];
	input.value = "";
	if (!file) return;
	const issue = logoProblem(file, side === "header_image" ? MAX_HEADER_IMAGE_BYTES : undefined);
	if (issue) {
		error = issue;
		return;
	}
	const reader = new FileReader();
	reader.onload = () => {
		profile.letterhead[side] = String(reader.result);
	};
	reader.readAsDataURL(file);
}

async function saveLetterheadPreset(asDefault = false) {
	const lhName = newLhName.trim();
	if (!lhName) {
		error = "Isi nama templat kop terlebih dahulu.";
		return;
	}
	error = null;
	try {
		const mode = profile.letterhead.mode === "image" ? "IMAGE" : "MANUAL";
		const res = await session.client.apiWrite<SavedLetterhead>("/letters/letterheads", {
			method: "POST",
			body: JSON.stringify({
				name: lhName,
				mode,
				config_json: profileForSave(profile).letterhead,
				is_default: asDefault,
			}),
		});
		letterheads = asDefault
			? [res.data, ...letterheads.map((l) => ({ ...l, is_default: false }))]
			: [res.data, ...letterheads];
		newLhName = "";
		notice = `Kop "${res.data.name}" disimpan ke pustaka kop surat.`;
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal menyimpan kop surat.";
	}
}

async function setDefaultLetterhead(id: string) {
	try {
		const res = await session.client.apiWrite<SavedLetterhead>(`/letters/letterheads/${encodeURIComponent(id)}`, {
			method: "PATCH",
			body: JSON.stringify({ is_default: true }),
		});
		letterheads = letterheads.map((l) => ({ ...l, is_default: l.id === res.data.id }));
		notice = `Kop "${res.data.name}" dijadikan default.`;
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal mengubah kop default.";
	}
}

async function deleteLetterheadPreset(id: string) {
	if (!(await confirmDialog({ title: "Hapus templat kop?", message: "Dokumen yang memakai templat ini kembali ke kop bawaan." }))) return;
	try {
		await session.client.apiWrite(`/letters/letterheads/${encodeURIComponent(id)}`, { method: "DELETE" });
		letterheads = letterheads.filter((l) => l.id !== id);
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal menghapus kop surat.";
	}
}

function loadLetterheadPreset(lh: SavedLetterhead) {
	profile.letterhead = {
		...profile.letterhead,
		...structuredClone(lh.config_json),
		mode: lh.mode === "IMAGE" ? "image" : "manual",
		enabled: true,
	};
	notice = `Kop "${lh.name}" dimuat ke pratinjau.`;
}

function numberOr(value: string, fallback: number | undefined): number | undefined {
	if (value.trim() === "") return fallback;
	const n = Number(value.replace(",", "."));
	return Number.isFinite(n) ? n : fallback;
}

const kindTabs = [
	{ key: "base", label: "Dasar" },
	...Object.entries(DOCUMENT_KINDS).map(([key, label]) => ({ key, label })),
];
const today = new Date();
</script>

<svelte:head>
	<title>Kop &amp; cetak · Edutren</title>
</svelte:head>

<PageHeader
	title="Kop & cetak"
	description="Atur kop, ukuran kertas, margin, dan huruf sekali untuk semua cetakan: surat, rapor, kartu identitas, sertifikat, dan kuitansi. Tiap jenis dokumen boleh punya pengaturan sendiri."
	icon="printer"
	crumbs={[{ label: "Admin", href: "/" }, { label: "Kop & cetak" }]}
>
	{#snippet actions()}
		{#if canManage}
			<Button icon="rotate" onclick={resetToDefault} disabled={loading || saving}>Kembalikan bawaan</Button>
			<Button variant="primary" icon="check" onclick={save} loading={saving} disabled={loading || !dirty}>
				Simpan
			</Button>
		{/if}
	{/snippet}
</PageHeader>

{#if !canManage}
	<div class="mb-4">
		<Banner tone="info">Anda dapat melihat pengaturan ini. Perubahan kop dan ukuran kertas dilakukan oleh admin ruang kerja.</Banner>
	</div>
{/if}
{#if notice}
	<div class="mb-4"><Banner tone="success" onDismiss={() => (notice = null)}>{notice}</Banner></div>
{/if}
{#if error}
	<div class="mb-4"><Banner tone="danger" onDismiss={() => (error = null)}>{error}</Banner></div>
{/if}

<Tabs tabs={kindTabs} active={tab} onChange={(k) => (tab = k as typeof tab)} label="Jenis dokumen" />

<div class="grid gap-5 lg:grid-cols-[minmax(0,26rem)_minmax(0,1fr)]">
	<fieldset class="min-w-0 space-y-5" disabled={!canManage || loading}>
		{#if tab === "base"}
			<section class="space-y-3 rounded-xl border border-slate-200 bg-white p-4">
				<h2 class="text-base font-semibold text-slate-900">Kertas &amp; huruf</h2>
				<p class="text-sm text-slate-600">
					Pengaturan dasar dipakai semua cetakan kecuali jenis dokumen yang diatur sendiri pada tab di atas.
				</p>
				<div class="grid gap-3 sm:grid-cols-2">
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Ukuran kertas</span>
						<select class={controlClass} bind:value={profile.paper}>
							{#each Object.entries(PAPERS) as [code, paper] (code)}
								<option value={code}>{paper.label}</option>
							{/each}
						</select>
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Arah kertas</span>
						<select class={controlClass} bind:value={profile.orientation}>
							<option value="portrait">Tegak (portrait)</option>
							<option value="landscape">Mendatar (landscape)</option>
						</select>
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Jenis huruf</span>
						<select class={controlClass} bind:value={profile.font_family}>
							{#each Object.entries(FONTS) as [key, font] (key)}
								<option value={key}>{font.label}</option>
							{/each}
						</select>
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Ukuran huruf (pt)</span>
						<input class={controlClass} type="number" min="8" max="16" step="0.5" bind:value={profile.font_size_pt} />
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Jarak baris</span>
						<select class={controlClass} bind:value={profile.line_height}>
							{#each [1, 1.15, 1.5, 2] as h (h)}
								<option value={h}>{String(h).replace(".", ",")}</option>
							{/each}
						</select>
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Tempat penandatanganan</span>
						<input class={controlClass} maxlength="80" placeholder="mis. Jombang" bind:value={profile.place} />
					</label>
				</div>
				{#if profile.paper === "CUSTOM"}
					<div class="grid gap-3 sm:grid-cols-2">
						<label class={fieldLabelClass}>
							<span class={fieldLabelTextClass}>Lebar kustom (mm)</span>
							<input class={controlClass} type="number" min="40" max="600" bind:value={profile.custom_width_mm} />
						</label>
						<label class={fieldLabelClass}>
							<span class={fieldLabelTextClass}>Tinggi kustom (mm)</span>
							<input class={controlClass} type="number" min="40" max="600" bind:value={profile.custom_height_mm} />
						</label>
					</div>
				{/if}
				<div>
					<p class="{fieldLabelTextClass} text-sm">Margin (mm)</p>
					<div class="grid grid-cols-2 gap-3 sm:grid-cols-4">
						{#each [["top", "Atas"], ["right", "Kanan"], ["bottom", "Bawah"], ["left", "Kiri"]] as [side, text] (side)}
							<label class={fieldLabelClass}>
								<span class="mb-1 block text-xs text-slate-600">{text}</span>
								<input
									class={controlClass}
									type="number"
									min="0"
									max="50"
									bind:value={profile.margin_mm[side as "top" | "right" | "bottom" | "left"]}
								/>
							</label>
						{/each}
					</div>
				</div>
			</section>

			<section class="space-y-3 rounded-xl border border-slate-200 bg-white p-4">
				<div class="flex items-start justify-between gap-3">
					<div>
						<h2 class="text-base font-semibold text-slate-900">Kop surat</h2>
						<p class="text-sm text-slate-600">Pilih mode manual (logo + teks) atau unggah gambar kop penuh (PNG, JPG, WebP, atau SVG aman).</p>
					</div>
					<label class="flex min-h-11 shrink-0 items-center gap-2 text-sm text-slate-800">
						<input type="checkbox" class="size-4 accent-teal-700" bind:checked={profile.letterhead.enabled} />
						Tampilkan
					</label>
				</div>
				<div class="flex gap-1 rounded-lg bg-slate-100 p-1" role="tablist" aria-label="Mode kop surat">
					<button type="button" role="tab" aria-selected={profile.letterhead.mode !== "image"} class="min-h-9 flex-1 rounded-md text-xs font-medium {profile.letterhead.mode !== 'image' ? 'bg-teal-800 text-white' : 'text-slate-700'}" onclick={() => (profile.letterhead.mode = "manual")}>Mode manual (logo &amp; teks)</button>
					<button type="button" role="tab" aria-selected={profile.letterhead.mode === "image"} class="min-h-9 flex-1 rounded-md text-xs font-medium {profile.letterhead.mode === 'image' ? 'bg-teal-800 text-white' : 'text-slate-700'}" onclick={() => (profile.letterhead.mode = "image")}>Mode gambar kop penuh</button>
				</div>
				{#if profile.letterhead.mode === "image"}
					<div class="space-y-3 rounded-lg border border-dashed border-slate-300 p-3">
						<p class="text-sm font-medium text-slate-800">Gambar kop surat penuh (maks. 512 KB)</p>
						{#if profile.letterhead.header_image}
							<img src={profile.letterhead.header_image} alt="Kop surat" class="max-h-28 w-full rounded border border-slate-200 bg-white object-contain" />
						{/if}
						<div class="flex flex-wrap gap-2">
							<label class="inline-flex min-h-11 cursor-pointer items-center rounded-md border border-slate-300 px-3 text-sm font-medium text-slate-800 hover:bg-slate-50">
								Unggah kop PNG/JPG/WebP/SVG
								<input class="sr-only" type="file" accept="image/png,image/jpeg,image/webp,image/svg+xml" onchange={(e) => pickLogo("header_image", e)} />
							</label>
							{#if profile.letterhead.header_image}
								<Button size="sm" variant="ghost" icon="x" onclick={() => (profile.letterhead.header_image = null)}>Hapus</Button>
							{/if}
						</div>
						<div class="grid grid-cols-2 gap-3">
							<label class={fieldLabelClass}><span class="text-xs text-slate-600">Tinggi kop (mm)</span><input class={controlClass} type="number" min="10" max="100" bind:value={profile.letterhead.header_height_mm} placeholder="Otomatis" /></label>
							<label class={fieldLabelClass}><span class="text-xs text-slate-600">Lebar kop (mm)</span><input class={controlClass} type="number" min="50" max="300" bind:value={profile.letterhead.header_width_mm} placeholder="100%" /></label>
						</div>
					</div>
				{:else}
				<div class="grid gap-3 sm:grid-cols-2">
					{#each [["logo", "Logo kiri"], ["logo_right", "Logo kanan (opsional)"]] as [side, text] (side)}
						{@const key = side as "logo" | "logo_right"}
						<div class="rounded-lg border border-dashed border-slate-300 p-3">
							<p class="mb-2 text-sm font-medium text-slate-800">{text}</p>
							<div class="flex items-center gap-3">
								{#if profile.letterhead[key]}
									<img src={profile.letterhead[key]} alt="" class="size-12 rounded border border-slate-200 bg-white object-contain" />
								{:else}
									<span class="grid size-12 place-items-center rounded border border-slate-200 text-slate-400"><Icon name="upload" size={18} /></span>
								{/if}
								<div class="flex flex-wrap gap-2">
									<label class="inline-flex min-h-11 cursor-pointer items-center rounded-md border border-slate-300 px-3 text-sm font-medium text-slate-800 hover:bg-slate-50">
										Pilih gambar
										<input class="sr-only" type="file" accept="image/png,image/jpeg,image/webp,image/svg+xml" onchange={(e) => pickLogo(key, e)} />
									</label>
									{#if profile.letterhead[key]}
										<Button size="sm" variant="ghost" icon="x" onclick={() => (profile.letterhead[key] = null)}>Hapus</Button>
									{/if}
								</div>
							</div>
						</div>
					{/each}
				</div>
				<div class="grid gap-3 sm:grid-cols-3">
					<label class={fieldLabelClass}><span class="text-xs text-slate-600">Ukuran logo (mm)</span><input class={controlClass} type="number" min="8" max="60" bind:value={profile.letterhead.logo_size_mm} placeholder="22" /></label>
					<label class={fieldLabelClass}><span class="text-xs text-slate-600">Geser X logo (mm)</span><input class={controlClass} type="number" min="-50" max="50" bind:value={profile.letterhead.logo_offset_x_mm} placeholder="0" /></label>
					<label class={fieldLabelClass}><span class="text-xs text-slate-600">Geser Y logo (mm)</span><input class={controlClass} type="number" min="-30" max="30" bind:value={profile.letterhead.logo_offset_y_mm} placeholder="0" /></label>
				</div>
				<div class="space-y-2">
					{#each profile.letterhead.lines as line, index (index)}
						<div class="rounded-lg border border-slate-200 p-2">
							<input
								class={controlClass}
								maxlength="160"
								aria-label="Baris kop {index + 1}"
								placeholder="Teks baris {index + 1}"
								bind:value={line.text}
							/>
							<div class="mt-2 flex flex-wrap items-center gap-2">
								<select class="{controlClass} w-auto" aria-label="Ukuran baris {index + 1}" bind:value={line.size}>
									{#each Object.entries(LINE_SIZES) as [size, info] (size)}
										<option value={size as LineSize}>{info.label}</option>
									{/each}
								</select>
								<label class="flex min-h-11 items-center gap-2 text-sm text-slate-800">
									<input type="checkbox" class="size-4 accent-teal-700" bind:checked={line.bold} />
									Tebal
								</label>
								<span class="ml-auto flex gap-1">
									<button type="button" class="grid size-11 place-items-center rounded-md text-slate-600 hover:bg-slate-100" aria-label="Naikkan baris {index + 1}" onclick={() => moveLine(index, -1)}><Icon name="chevron-up" size={16} /></button>
									<button type="button" class="grid size-11 place-items-center rounded-md text-slate-600 hover:bg-slate-100" aria-label="Turunkan baris {index + 1}" onclick={() => moveLine(index, 1)}><Icon name="chevron-down" size={16} /></button>
									<button type="button" class="grid size-11 place-items-center rounded-md text-red-700 hover:bg-red-50" aria-label="Hapus baris {index + 1}" onclick={() => removeLine(index)}><Icon name="x" size={16} /></button>
								</span>
							</div>
						</div>
					{/each}
					<Button icon="plus" size="sm" onclick={addLine} disabled={profile.letterhead.lines.length >= MAX_LINES}>Tambah baris</Button>
				</div>
				{/if}
				<div class="grid gap-3 sm:grid-cols-2">
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Perataan teks</span>
						<select class={controlClass} bind:value={profile.letterhead.align}>
							<option value="center">Tengah</option>
							<option value="left">Kiri</option>
							<option value="right">Kanan</option>
						</select>
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Garis bawah kop</span>
						<select class={controlClass} bind:value={profile.letterhead.rule}>
							{#each Object.entries(RULES) as [rule, text] (rule)}
								<option value={rule as RuleStyle}>{text}</option>
							{/each}
						</select>
					</label>
					<label class={fieldLabelClass}>
						<span class="text-xs text-slate-600">Warna teks kop</span>
						<input class="h-11 w-full cursor-pointer rounded-md border border-slate-300 bg-white" type="color" value={profile.letterhead.text_color ?? "#000000"} oninput={(e) => (profile.letterhead.text_color = e.currentTarget.value)} />
					</label>
					<label class={fieldLabelClass}>
						<span class="text-xs text-slate-600">Warna garis pembatas</span>
						<input class="h-11 w-full cursor-pointer rounded-md border border-slate-300 bg-white" type="color" value={profile.letterhead.rule_color ?? "#000000"} oninput={(e) => (profile.letterhead.rule_color = e.currentTarget.value)} />
					</label>
					<label class={fieldLabelClass}>
						<span class="text-xs text-slate-600">Ketebalan garis (mm)</span>
						<input class={controlClass} type="number" min="0.2" max="4" step="0.1" bind:value={profile.letterhead.rule_thickness_mm} placeholder="0.5" />
					</label>
					<label class={fieldLabelClass}>
						<span class="text-xs text-slate-600">Jarak baris kop</span>
						<input class={controlClass} type="number" min="1" max="2.2" step="0.05" bind:value={profile.letterhead.line_height} placeholder="1.25" />
					</label>
				</div>
			</section>

			<section class="space-y-3 rounded-xl border border-slate-200 bg-white p-4">
				<div>
					<h2 class="text-base font-semibold text-slate-900">Pustaka kop surat tersimpan</h2>
					<p class="text-sm text-slate-600">Simpan beberapa versi kop (mis. Yayasan, Sekolah, Panitia) untuk dipilih langsung di Studio Surat.</p>
				</div>
				<div class="flex flex-wrap gap-2">
					<input class="{controlClass} flex-1" placeholder="Nama kop baru (mis. Kop SMA)" bind:value={newLhName} />
					<Button size="sm" icon="plus" onclick={() => saveLetterheadPreset(false)}>Simpan kop</Button>
					<Button size="sm" variant="primary" onclick={() => saveLetterheadPreset(true)}>Simpan &amp; Default</Button>
				</div>
				<ul class="space-y-2">
					{#each letterheads as lh (lh.id)}
						<li class="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-slate-200 px-3 py-2 text-sm">
							<div>
								<div class="font-medium text-slate-900">{lh.name}{lh.is_default ? " · Default" : ""}</div>
								<div class="text-xs text-slate-500">Mode: {lh.mode === "IMAGE" ? "Gambar penuh" : "Manual"}</div>
							</div>
							<div class="flex flex-wrap gap-1">
								<Button size="sm" variant="ghost" onclick={() => loadLetterheadPreset(lh)}>Muat</Button>
								{#if !lh.is_default}
									<Button size="sm" variant="ghost" onclick={() => setDefaultLetterhead(lh.id)}>Default</Button>
								{/if}
								<Button size="sm" variant="ghost" onclick={() => deleteLetterheadPreset(lh.id)}>Hapus</Button>
							</div>
						</li>
					{:else}
						<li class="text-xs text-slate-500">Belum ada templat kop tersimpan.</li>
					{/each}
				</ul>
			</section>
		{:else if override}
			{#if tab === "id_cards"}
				<Banner tone="info" title="Terkait ke modul Kartu Identitas (ID Card)">
					<p>Ukuran standar kartu identitas adalah <strong>CR80 (85,6 × 54 mm)</strong> mendatar dengan margin 3 mm tanpa kop surat. Pengaturan desain, foto, QR, dan cetak massal dilakukan langsung di modul Kartu Identitas.</p>
					<div class="mt-2 flex flex-wrap gap-2">
						<Button size="sm" variant="primary" href="/modules/id_cards/designer">Buka desainer kartu</Button>
						<Button size="sm" variant="secondary" href="/modules/id_cards/bulk-print">Buka cetak kartu</Button>
					</div>
				</Banner>
			{/if}
			<section class="space-y-3 rounded-xl border border-slate-200 bg-white p-4">
				<h2 class="text-base font-semibold text-slate-900">{DOCUMENT_KINDS[tab]}</h2>
				<p class="text-sm text-slate-600">
					{#if tab === "id_cards"}
						Bawaan kartu identitas memakai CR80 (85,6 × 54 mm), mendatar, margin 3 mm, dan huruf 8 pt tanpa kop surat.
					{:else}
						Kolom yang dibiarkan "Ikuti dasar" memakai pengaturan tab Dasar. Contoh: rapor di kertas F4 dengan huruf Arial, surat tetap A4.
					{/if}
				</p>
				<div class="grid gap-3 sm:grid-cols-2">
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Ukuran kertas</span>
						<select class={controlClass} value={override.paper ?? ""} onchange={(e) => setOverride("paper", (e.currentTarget.value || undefined) as PaperCode | undefined)}>
							<option value="">Ikuti dasar</option>
							{#each Object.entries(PAPERS) as [code, paper] (code)}
								<option value={code}>{paper.label}</option>
							{/each}
						</select>
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Arah kertas</span>
						<select class={controlClass} value={override.orientation ?? ""} onchange={(e) => setOverride("orientation", (e.currentTarget.value || undefined) as "portrait" | "landscape" | undefined)}>
							<option value="">Ikuti dasar</option>
							<option value="portrait">Tegak (portrait)</option>
							<option value="landscape">Mendatar (landscape)</option>
						</select>
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Jenis huruf</span>
						<select class={controlClass} value={override.font_family ?? ""} onchange={(e) => setOverride("font_family", (e.currentTarget.value || undefined) as FontKey | undefined)}>
							<option value="">Ikuti dasar</option>
							{#each Object.entries(FONTS) as [key, font] (key)}
								<option value={key}>{font.label}</option>
							{/each}
						</select>
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Ukuran huruf (pt)</span>
						<input class={controlClass} type="number" min={tab === "id_cards" ? 6 : 8} max="16" step="0.5" placeholder={tab === "id_cards" ? "8 (bawaan kartu)" : "Ikuti dasar"} value={override.font_size_pt ?? ""} oninput={(e) => setOverride("font_size_pt", numberOr(e.currentTarget.value, undefined))} />
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Kop surat</span>
						<select
							class={controlClass}
							value={override.letterhead_enabled === undefined ? "" : String(override.letterhead_enabled)}
							onchange={(e) => setOverride("letterhead_enabled", e.currentTarget.value === "" ? undefined : e.currentTarget.value === "true")}
						>
							<option value="">Ikuti dasar</option>
							<option value="true">Tampilkan</option>
							<option value="false">Sembunyikan</option>
						</select>
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Margin</span>
						<select
							class={controlClass}
							value={override.margin_mm ? "custom" : ""}
							onchange={(e) => setOverride("margin_mm", e.currentTarget.value ? (tab === "id_cards" ? { top: 3, right: 3, bottom: 3, left: 3 } : { ...profile.margin_mm }) : undefined)}
						>
							<option value="">Ikuti dasar</option>
							<option value="custom">Atur sendiri</option>
						</select>
					</label>
				</div>
				{#if override.margin_mm}
					<div class="grid grid-cols-2 gap-3 sm:grid-cols-4">
						{#each [["top", "Atas"], ["right", "Kanan"], ["bottom", "Bawah"], ["left", "Kiri"]] as [side, text] (side)}
							{@const key = side as "top" | "right" | "bottom" | "left"}
							<label class={fieldLabelClass}>
								<span class="mb-1 block text-xs text-slate-600">{text} (mm)</span>
								<input
									class={controlClass}
									type="number"
									min="0"
									max="50"
									value={override.margin_mm[key]}
									oninput={(e) => setOverride("margin_mm", { ...(override.margin_mm ?? profile.margin_mm), [key]: numberOr(e.currentTarget.value, 0) ?? 0 })}
								/>
							</label>
						{/each}
					</div>
				{/if}
			</section>
		{/if}
		{#if dirty && canManage}
			<p class="text-sm text-amber-800">Ada perubahan yang belum disimpan.</p>
		{/if}
	</fieldset>

	<div class="min-w-0 space-y-3 lg:sticky lg:top-4 lg:self-start">
		<div class="flex flex-wrap items-center justify-between gap-2">
			<h2 class="text-base font-semibold text-slate-900">Pratinjau</h2>
			{#if tab === "base"}
				<label class="flex items-center gap-2 text-sm text-slate-700">
					Contoh
					<select class="{controlClass} w-auto" bind:value={previewKind}>
						{#each Object.entries(DOCUMENT_KINDS) as [key, label] (key)}
							<option value={key}>{label}</option>
						{/each}
					</select>
				</label>
			{/if}
		</div>
		<p class="text-xs text-slate-600">
			{PAPERS[layout.paper].label} · {layout.orientation === "portrait" ? "tegak" : "mendatar"} · {FONTS[(tab !== "base" && override?.font_family) || profile.font_family].label} {layout.fontSizePt} pt
		</p>
		<PrintSheet {layout} label="Pratinjau kop dan halaman" letterhead={layout.kind !== "id_cards"}>
			{#if layout.kind === "id_cards"}
				<div style="display:flex;flex-direction:column;justify-content:space-between;height:100%;gap:2mm;border:0.3mm solid #0f766e;border-radius:2mm;padding:2.5mm;box-sizing:border-box;">
					<div style="display:flex;justify-content:space-between;align-items:center;border-bottom:0.3mm solid #cbd5e1;padding-bottom:1.5mm;">
						<strong style="font-size:1.05em;color:#0f766e;letter-spacing:0.02em;">{session.activeContext?.workspace_name || "NAMA LEMBAGA"}</strong>
						<span style="font-size:0.75em;color:#475569;">KARTU IDENTITAS</span>
					</div>
					<div style="display:flex;align-items:center;gap:3mm;flex:1;">
						<div style="width:16mm;height:21mm;border:0.3mm solid #94a3b8;background:#f1f5f9;display:flex;align-items:center;justify-content:center;font-size:0.7em;color:#64748b;flex-shrink:0;">FOTO</div>
						<div style="line-height:1.35;min-width:0;flex:1;">
							<div style="font-weight:700;font-size:1.1em;">Nama Pemegang Kartu</div>
							<div style="font-size:0.85em;color:#334155;">No. Induk: 0012345678</div>
							<div style="font-size:0.8em;color:#64748b;">Status: Aktif · CR80 ({layout.widthMm} × {layout.heightMm} mm)</div>
						</div>
						<div style="width:12mm;height:12mm;border:0.3mm solid #334155;display:flex;align-items:center;justify-content:center;font-size:0.65em;flex-shrink:0;">QR</div>
					</div>
					<div style="display:flex;justify-content:space-between;font-size:0.7em;color:#64748b;border-top:0.2mm solid #e2e8f0;padding-top:1mm;">
						<span>Berlaku selama aktif</span>
						<span>Kartu Non-Tunai / ID</span>
					</div>
				</div>
			{:else}
				<div style="text-align:center;margin-bottom:1em">
					<strong style="text-decoration:underline">CONTOH {DOCUMENT_KINDS[layout.kind].toUpperCase()}</strong>
					<div>Nomor: 001/CONTOH/{today.getFullYear()}</div>
				</div>
				<p>Dengan hormat,</p>
				<p>
					Halaman ini menunjukkan tampilan cetak dengan kop, ukuran kertas, margin, dan huruf yang sedang diatur.
					Teks surat dan rapor mengikuti jenis huruf serta jarak baris di sebelah kiri.
				</p>
				<p>Demikian, atas perhatiannya kami ucapkan terima kasih.</p>
				<div style="margin-top:2em;margin-left:55%">
					<div>{layout.place ? `${layout.place}, ` : ""}{longDate(today)}</div>
					<div>Kepala Lembaga,</div>
					<div style="height:4.5em"></div>
					<div style="font-weight:700;text-decoration:underline">Nama Penandatangan</div>
				</div>
			{/if}
		</PrintSheet>
		<Button icon="printer" onclick={() => window.print()}>Cetak contoh</Button>
	</div>
</div>
