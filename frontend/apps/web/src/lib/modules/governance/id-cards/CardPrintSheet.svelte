<script lang="ts">
// Bulk ID card generation (from DB members: students/employees) & multi-card sheet printing
// with crop marks, custom gap, custom card size override, mirrored backs, and PDF print.
import { onMount } from "svelte";
import { session } from "#lib";
import { homeCrumb } from "../../../app/shell/sessionNav";
import { viewHref } from "../../../app/viewSlugs";
import { loadPrintProfile } from "../../../print/loadProfile";
import PrintSheet from "../../../print/PrintSheet.svelte";
import { defaultProfile, PAPERS, type PaperCode, type PrintProfile, resolveLayout } from "../../../print/profile";
import { controlClass, fieldLabelClass, fieldLabelTextClass, searchClass } from "../../../shared/ui/form/control";
import { Banner, Button, confirmDialog, Dialog, EmptyState, Icon, PageHeader } from "../../../shared/ui/index";
import CardFace from "./CardFace.svelte";
import { type CardSide, cardSize, defaultBack, defaultFront, normalizeSide } from "./design";

const { code = "id_cards" }: { code?: string; viewKey?: string; portal?: boolean } = $props();

interface CardRow {
	id: string;
	holder_name: string;
	card_uid: string | null;
	card_version: number;
	status: string;
	issued_at: string;
}
interface Candidate {
	person_id: string;
	full_name: string;
	role: string;
	number: string | null;
	unit: string | null;
	status: string;
	photo_url: string | null;
}
interface PrintCard {
	id: string;
	template_id: string | null;
	holder_name: string;
	card_uid: string | null;
	qr_payload: string;
	public_token: string | null;
	verify_url: string | null;
	valid_until: string | null;
	joined_at: string | null;
	photo_url: string | null;
	status: string;
	role: string;
	number: string | null;
	unit: string | null;
}
interface Template {
	id: string;
	name: string;
	size_code: string;
	width_mm?: number | null;
	height_mm?: number | null;
	front_json: unknown;
	back_json: unknown;
	is_default?: boolean;
}

const MAX = 200;
let mode = $state<"issued" | "members">("issued");
let profile = $state<PrintProfile>(defaultProfile());
let cards = $state<CardRow[]>([]);
let cursor = $state<string | null>(null);
let candidates = $state<Candidate[]>([]);
let templates = $state<Template[]>([]);
let templateId = $state("");
let selectedCards = $state<Set<string>>(new Set());
let selectedMembers = $state<Set<string>>(new Set());

let search = $state("");
let roleFilter = $state("ALL");
let unitFilter = $state("");
let validUntil = $state("");
let onlyActive = $state(true);
let withBack = $state(true);
let cutMarks = $state(true);
let gapMm = $state(4);
let overrideSize = $state(false);
let overrideW = $state(85.6);
let overrideH = $state(54);

let printCards = $state<PrintCard[]>([]);
let loading = $state(true);
let preparing = $state(false);
let issuing = $state(false);
let exportingPdf = $state(false);
let error = $state<string | null>(null);
let notice = $state<string | null>(null);
let uidDialog = $state(false);
let uidCsvText = $state("");
let uidBusy = $state(false);
let uidError = $state("");

/** The printer stays the same, so its sheet is asked for once per device. */
const STORED = "edutren.card-sheet";
type Sheet = { paper: PaperCode; orientation: "portrait" | "landscape"; margin: number };
let sheet = $state<Partial<Sheet>>({});
/** What was picked here, over what the workspace saved earlier. */
const layout = $derived(
	resolveLayout(
		{
			...profile,
			overrides: {
				...profile.overrides,
				id_cards: {
					...profile.overrides?.id_cards,
					...(sheet.paper ? { paper: sheet.paper } : {}),
					...(sheet.orientation ? { orientation: sheet.orientation } : {}),
					...(sheet.margin === undefined
						? {}
						: { margin_mm: { top: sheet.margin, right: sheet.margin, bottom: sheet.margin, left: sheet.margin } }),
				},
			},
		},
		"id_cards",
	),
);
function setSheet(change: Partial<Sheet>) {
	sheet = { ...sheet, ...change };
	try {
		localStorage.setItem(STORED, JSON.stringify(sheet));
	} catch {
		// Private windows may refuse; the choice then lasts for this visit.
	}
}
function setPaper(paper: PaperCode) {
	// A card printer takes one card lying down; an office printer takes a sheet upright.
	setSheet(paper === "CR80" ? { paper, orientation: "landscape", margin: 3 } : { paper, orientation: "portrait", margin: 8 });
}
const template = $derived(templates.find((t) => t.id === templateId) ?? null);
const front = $derived<CardSide>(normalizeSide(template?.front_json, defaultFront()));
const back = $derived<CardSide>(normalizeSide(template?.back_json, defaultBack()));
const baseSize = $derived(
	cardSize(template?.size_code, front.orientation ?? "landscape", template?.width_mm, template?.height_mm),
);
const size = $derived(overrideSize ? { width: Math.max(30, overrideW), height: Math.max(30, overrideH) } : baseSize);

const visibleCards = $derived(
	cards.filter(
		(c) =>
			(!onlyActive || c.status === "ACTIVE") &&
			(!search.trim() ||
				c.holder_name.toLowerCase().includes(search.trim().toLowerCase()) ||
				(c.card_uid ?? "").toLowerCase().includes(search.trim().toLowerCase())),
	),
);
const contentW = $derived(layout.widthMm - layout.margin.left - layout.margin.right);
const contentH = $derived(layout.heightMm - layout.margin.top - layout.margin.bottom);
const cols = $derived(Math.max(1, Math.floor((contentW + gapMm) / (size.width + gapMm))));
const rows = $derived(Math.max(1, Math.floor((contentH + gapMm) / (size.height + gapMm))));
const perPage = $derived(cols * rows);
const pages = $derived.by(() => {
	const out: PrintCard[][] = [];
	for (let i = 0; i < printCards.length; i += perPage) out.push(printCards.slice(i, i + perPage));
	return out;
});
const institution = $derived(session.activeContext?.workspace_name ?? "");

onMount(async () => {
	try {
		const [loaded, tpl] = await Promise.all([
			loadPrintProfile(),
			session.client.apiList<{ data: Template[] }>("/id_cards/templates", "limit=100"),
		]);
		profile = loaded;
		try {
			sheet = JSON.parse(localStorage.getItem(STORED) ?? "{}") ?? {};
			if (sheet.paper && !(sheet.paper in PAPERS)) sheet = {};
		} catch {
			sheet = {};
		}
		templates = tpl.data ?? [];
		templateId = (templates.find((tpl) => tpl.is_default) ?? templates[0])?.id ?? "";
		await Promise.all([loadCards(), loadCandidates()]);
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal memuat data kartu.";
	} finally {
		loading = false;
	}
});

async function loadCards(more = false) {
	const query = `limit=100${more && cursor ? `&cursor=${encodeURIComponent(cursor)}` : ""}`;
	const res = await session.client.apiList<{
		data: CardRow[];
		meta?: { next_cursor?: string | null };
		next_cursor?: string | null;
	}>("/id_cards", query);
	cards = more ? [...cards, ...(res.data ?? [])] : (res.data ?? []);
	cursor = res.meta?.next_cursor ?? res.next_cursor ?? null;
}

async function loadCandidates() {
	const params = new URLSearchParams();
	if (roleFilter !== "ALL") params.set("role", roleFilter);
	if (unitFilter.trim()) params.set("unit", unitFilter.trim());
	if (search.trim()) params.set("q", search.trim());
	params.set("limit", "200");
	const res = await session.client.api<Candidate[]>(`/id_cards/candidates?${params.toString()}`);
	candidates = res ?? [];
}

function toggleSet(current: Set<string>, id: string): Set<string> {
	const next = new Set(current);
	if (next.has(id)) next.delete(id);
	else if (next.size < MAX) next.add(id);
	return next;
}

function toggleAllCards() {
	const allOn = visibleCards.length > 0 && visibleCards.every((c) => selectedCards.has(c.id));
	const next = new Set(selectedCards);
	for (const card of visibleCards) {
		if (allOn) next.delete(card.id);
		else if (next.size < MAX) next.add(card.id);
	}
	selectedCards = next;
}

function toggleAllMembers() {
	const allOn = candidates.length > 0 && candidates.every((c) => selectedMembers.has(c.person_id));
	const next = new Set(selectedMembers);
	for (const c of candidates) {
		if (allOn) next.delete(c.person_id);
		else if (next.size < MAX) next.add(c.person_id);
	}
	selectedMembers = next;
}

async function prepare(ids: string[]) {
	if (!ids.length) return;
	preparing = true;
	error = null;
	try {
		printCards = await session.client.api<PrintCard[]>(
			`/id_cards/print-data?ids=${ids.map(encodeURIComponent).join(",")}`,
		);
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal menyiapkan lembar cetak.";
	} finally {
		preparing = false;
	}
}

async function bulkIssueAndPreview() {
	if (!selectedMembers.size) return;
	if (!(await confirmDialog({ title: `Terbitkan ${selectedMembers.size} kartu baru?`, message: "Kartu lama milik pemegang yang sama akan dicabut.", confirmLabel: "Terbitkan", tone: "primary" }))) return;
	issuing = true;
	error = null;
	notice = null;
	try {
		const res = await session.client.apiWrite<CardRow[]>("/id_cards/bulk-issue", {
			method: "POST",
			body: JSON.stringify({
				template_id: templateId || null,
				person_ids: [...selectedMembers],
				valid_until: validUntil || null,
			}),
		});
		const created = res.data ?? [];
		notice = `${created.length} kartu berhasil diterbitkan dan siap dicetak.`;
		await loadCards(false);
		await prepare(created.map((c) => c.id));
		selectedMembers = new Set();
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal menerbitkan kartu massal.";
	} finally {
		issuing = false;
	}
}

async function downloadServerPdf() {
	if (!printCards.length) return;
	exportingPdf = true;
	error = null;
	try {
		const blob = await session.client.downloadIdCardSheetPdf({
			card_ids: printCards.map((c) => c.id),
			sheet_width_mm: layout.widthMm,
			sheet_height_mm: layout.heightMm,
			margin_mm: Math.max(layout.margin.left, layout.margin.top),
			card_width_mm: size.width,
			card_height_mm: size.height,
			gap_mm: gapMm,
			cut_marks: cutMarks,
			include_back: withBack,
		});
		const url = URL.createObjectURL(blob);
		const a = document.createElement("a");
		a.href = url;
		a.download = "lembar-kartu-id.pdf";
		a.click();
		URL.revokeObjectURL(url);
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal mengunduh PDF lembar kartu.";
	} finally {
		exportingPdf = false;
	}
}

async function expireOverdueCards() {
	error = null;
	notice = null;
	try {
		const res = await session.client.apiWrite<{ expired: number }>("/id_cards/expire-overdue", {
			method: "POST",
			body: JSON.stringify({}),
		});
		notice = `${res.data?.expired ?? 0} kartu lewat masa berlaku ditandai kedaluwarsa.`;
		await loadCards(false);
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal memperbarui status kartu kedaluwarsa.";
	}
}

async function importRfidUids() {
	const items = uidCsvText
		.split(/\r?\n/)
		.map((l) => l.trim())
		.filter(Boolean)
		.map((l) => {
			const [number = "", card_uid = ""] = l.split(/[;,]/).map((s) => s.trim());
			return { number, card_uid };
		})
		.filter((i) => i.number && i.card_uid);
	if (!items.length) {
		uidError = "Isi minimal satu baris format: NIS/NIP;UID_KARTU";
		return;
	}
	uidBusy = true;
	uidError = "";
	try {
		const res = await session.client.apiWrite<{ updated: number; skipped: number }>("/id_cards/import-uids", {
			method: "POST",
			body: JSON.stringify({ items }),
		});
		uidDialog = false;
		uidCsvText = "";
		notice = `Impor UID selesai: ${res.data?.updated ?? 0} diperbarui, ${res.data?.skipped ?? 0} dilewati.`;
		await loadCards(false);
	} catch (e) {
		uidError = e instanceof Error ? e.message : "Gagal mengimpor UID kartu.";
	} finally {
		uidBusy = false;
	}
}

function position(index: number, mirrored: boolean) {
	const row = Math.floor(index / cols);
	const col = index % cols;
	const c = mirrored ? cols - 1 - col : col;
	const usedW = cols * size.width + (cols - 1) * gapMm;
	const offsetX = Math.max(0, (contentW - usedW) / 2);
	return `left:${offsetX + c * (size.width + gapMm)}mm;top:${row * (size.height + gapMm)}mm`;
}

const dateText = (value: string) => new Intl.DateTimeFormat("id-ID", { dateStyle: "medium" }).format(new Date(value));
</script>

<div class="space-y-4">
	<PageHeader
		title="Terbit &amp; Cetak Massal Kartu"
		description="Terbitkan kartu langsung dari daftar siswa/pegawai atau pilih kartu yang sudah terbit untuk dicetak multi-kartu per lembar dengan tanda potong."
		icon="printer"
		crumbs={[
			homeCrumb(),
			{ label: "Kartu Identitas", href: `/modules/${code}` },
			{ label: "Cetak Massal" },
		]}
	>
		{#snippet actions()}
			<Button size="sm" icon="upload" onclick={() => { uidError = ""; uidDialog = true; }}>Impor UID</Button>
			<Button size="sm" icon="clock" onclick={expireOverdueCards}>Cek Kedaluwarsa</Button>
			<Button size="sm" href={viewHref(code, "desainer")} icon="palette">Desainer kartu</Button>
			<Button size="sm" icon="download" onclick={downloadServerPdf} loading={exportingPdf} disabled={!printCards.length}>PDF Server</Button>
			<Button size="sm" variant="primary" icon="printer" onclick={() => window.print()} disabled={!printCards.length}>Cetak</Button>
		{/snippet}
	</PageHeader>

	{#if notice}<Banner tone="success" onDismiss={() => (notice = null)}>{notice}</Banner>{/if}
	{#if error}<Banner tone="danger" onDismiss={() => (error = null)}>{error}</Banner>{/if}

	<div class="flex gap-1 rounded-lg border border-slate-200 bg-white p-1 sm:w-fit" role="tablist">
		<button type="button" role="tab" aria-selected={mode === "issued"} class="min-h-10 rounded-md px-4 text-sm font-medium {mode === 'issued' ? 'bg-teal-800 text-white' : 'text-slate-700'}" onclick={() => (mode = "issued")}>Kartu terbit</button>
		<button type="button" role="tab" aria-selected={mode === "members"} class="min-h-10 rounded-md px-4 text-sm font-medium {mode === 'members' ? 'bg-teal-800 text-white' : 'text-slate-700'}" onclick={() => (mode = "members")}>Terbitkan massal dari anggota</button>
	</div>

	{#if loading}
		<p class="text-sm text-slate-600">Memuat data...</p>
	{:else}
		<div class="grid gap-5 xl:grid-cols-[minmax(0,25rem)_minmax(0,1fr)]">
			<section class="min-w-0 space-y-3 rounded-xl border border-slate-200 bg-white p-4">
				<label class={fieldLabelClass}>
					<span class={fieldLabelTextClass}>Desain kartu</span>
					<select class={controlClass} bind:value={templateId}>
						{#if !templates.length}<option value="">Desain contoh bawaan</option>{/if}
						{#each templates as tpl (tpl.id)}
							<option value={tpl.id}>{tpl.name}</option>
						{/each}
					</select>
				</label>

				<div class="grid grid-cols-2 gap-2">
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Kertas printer</span>
						<select class={controlClass} value={layout.paper} onchange={(e) => setPaper(e.currentTarget.value as PaperCode)}>
							{#each Object.entries(PAPERS).filter(([key]) => key !== "CUSTOM" || layout.paper === "CUSTOM") as [key, paper] (key)}
								<option value={key}>{key === "CR80" ? "Printer kartu (satu kartu)" : paper.label}</option>
							{/each}
						</select>
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Arah kertas</span>
						<select class={controlClass} value={layout.orientation} onchange={(e) => setSheet({ orientation: e.currentTarget.value as Sheet["orientation"] })}>
							<option value="portrait">Tegak</option>
							<option value="landscape">Mendatar</option>
						</select>
					</label>
				</div>
				<div class="grid grid-cols-2 gap-2 text-xs">
					<label class={fieldLabelClass}><span class="text-xs text-slate-600">Margin kertas (mm)</span><input class="{controlClass} h-9" type="number" min="0" max="50" value={layout.margin.top} oninput={(e) => setSheet({ margin: Math.min(50, Math.max(0, Number(e.currentTarget.value) || 0)) })} /></label>
					<label class="flex min-h-9 items-center gap-2 text-slate-800"><input type="checkbox" class="size-4 accent-teal-800" bind:checked={withBack} /> Sisi belakang</label>
					<label class="flex min-h-9 items-center gap-2 text-slate-800"><input type="checkbox" class="size-4 accent-teal-800" bind:checked={cutMarks} /> Tanda potong</label>
					<label class={fieldLabelClass}><span class="text-xs text-slate-600">Jarak (mm)</span><input class="{controlClass} h-9" type="number" min="0" max="15" bind:value={gapMm} /></label>
					<label class="flex min-h-9 items-end gap-2 pb-1 text-slate-800"><input type="checkbox" class="size-4 accent-teal-800" bind:checked={overrideSize} /> Ukuran kustom</label>
					{#if overrideSize}
						<label class={fieldLabelClass}><span class="text-xs text-slate-600">Lebar (mm)</span><input class="{controlClass} h-9" type="number" min="30" max="200" bind:value={overrideW} /></label>
						<label class={fieldLabelClass}><span class="text-xs text-slate-600">Tinggi (mm)</span><input class="{controlClass} h-9" type="number" min="30" max="200" bind:value={overrideH} /></label>
					{/if}
				</div>

				{#if mode === "issued"}
					<div class="relative">
						<Icon name="search" size={16} class="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-slate-400" />
						<input class={searchClass} type="search" placeholder="Cari nama atau UID" aria-label="Cari kartu" bind:value={search} />
					</div>
					<div class="flex items-center justify-between text-xs">
						<label class="flex items-center gap-2"><input type="checkbox" class="accent-teal-800" bind:checked={onlyActive} /> Hanya aktif</label>
						<button type="button" class="font-medium text-teal-800 hover:underline" onclick={toggleAllCards}>
							{visibleCards.length && visibleCards.every((c) => selectedCards.has(c.id)) ? "Batalkan semua" : "Pilih semua"}
						</button>
					</div>
					<ul class="max-h-72 divide-y divide-slate-100 overflow-y-auto rounded-lg border border-slate-200">
						{#each visibleCards as card (card.id)}
							<li>
								<label class="flex min-h-11 cursor-pointer items-center gap-3 px-3 py-1.5 hover:bg-slate-50">
									<input type="checkbox" class="size-4 accent-teal-800" checked={selectedCards.has(card.id)} onchange={() => (selectedCards = toggleSet(selectedCards, card.id))} />
									<span class="min-w-0 flex-1">
										<span class="block truncate text-sm font-medium text-slate-900">{card.holder_name}</span>
										<span class="block text-xs text-slate-600">v{card.card_version} · {dateText(card.issued_at)}{card.status !== "ACTIVE" ? " · dicabut" : ""}</span>
									</span>
								</label>
							</li>
						{:else}
							<li class="p-3 text-sm text-slate-600">Tidak ada kartu yang cocok.</li>
						{/each}
					</ul>
					{#if cursor}<Button size="sm" onclick={() => loadCards(true)}>Muat lainnya</Button>{/if}
					<p class="text-xs text-slate-600">{selectedCards.size} dipilih · {cols} × {rows} = {perPage} kartu/lembar.</p>
					<Button variant="primary" icon="eye" full onclick={() => prepare([...selectedCards])} loading={preparing} disabled={!selectedCards.size}>Tampilkan pratinjau</Button>
				{:else}
					<div class="grid grid-cols-2 gap-2">
						<select class="{controlClass} h-9 text-xs" bind:value={roleFilter} onchange={loadCandidates} aria-label="Filter peran">
							<option value="ALL">Semua kategori</option>
							<option value="STUDENT">Siswa / Mahasiswa</option>
							<option value="EMPLOYEE">Pegawai / Guru</option>
						</select>
						<input class="{controlClass} h-9 text-xs" placeholder="Filter kelas/divisi" bind:value={unitFilter} oninput={loadCandidates} />
					</div>
					<input class="{controlClass} h-9 text-xs" type="search" placeholder="Cari nama atau NIS/NIP" bind:value={search} oninput={loadCandidates} />
					<label class={fieldLabelClass}>
						<span class="text-xs text-slate-600">Masa berlaku kartu baru (opsional)</span>
						<input class="{controlClass} h-9 text-xs" type="date" bind:value={validUntil} />
					</label>
					<div class="flex items-center justify-between text-xs">
						<span class="text-slate-600">{candidates.length} anggota ditemukan</span>
						<button type="button" class="font-medium text-teal-800 hover:underline" onclick={toggleAllMembers}>
							{candidates.length && candidates.every((c) => selectedMembers.has(c.person_id)) ? "Batalkan semua" : "Pilih semua"}
						</button>
					</div>
					<ul class="max-h-72 divide-y divide-slate-100 overflow-y-auto rounded-lg border border-slate-200">
						{#each candidates as c (c.person_id)}
							<li>
								<label class="flex min-h-11 cursor-pointer items-center gap-3 px-3 py-1.5 hover:bg-slate-50">
									<input type="checkbox" class="size-4 accent-teal-800" checked={selectedMembers.has(c.person_id)} onchange={() => (selectedMembers = toggleSet(selectedMembers, c.person_id))} />
									{#if c.photo_url}
										<img src={c.photo_url} alt="" class="size-7 rounded-full object-cover" />
									{/if}
									<span class="min-w-0 flex-1">
										<span class="block truncate text-sm font-medium text-slate-900">{c.full_name}</span>
										<span class="block text-xs text-slate-600">{c.role === "STUDENT" ? "Siswa" : "Pegawai"}{c.unit ? ` · ${c.unit}` : ""}{c.number ? ` · ${c.number}` : ""}</span>
									</span>
								</label>
							</li>
						{:else}
							<li class="p-3 text-sm text-slate-600">Belum ada anggota aktif yang cocok.</li>
						{/each}
					</ul>
					<Button variant="primary" icon="plus" full onclick={bulkIssueAndPreview} loading={issuing} disabled={!selectedMembers.size}>
						Terbitkan {selectedMembers.size || ""} &amp; Siapkan Cetak
					</Button>
				{/if}
			</section>

			<div class="min-w-0 space-y-2">
				{#if !printCards.length}
					<EmptyState icon="printer" title="Belum ada pratinjau lembar cetak" description="Pilih kartu terbit atau terbitkan massal dari daftar anggota untuk melihat tata letak multi-kartu per halaman." />
				{:else}
					<p class="text-xs text-slate-600">
						{printCards.length} kartu · {perPage} kartu/lembar · {pages.length} lembar depan{withBack ? ` + ${pages.length} lembar belakang (bolak-balik sisi panjang)` : ""}.
					</p>
					<PrintSheet {layout} letterhead={false} label="Pratinjau lembar kartu">
						{#each pages as pageCards, p (p)}
							{#each withBack ? [false, true] : [false] as isBack (isBack)}
								<div class="page" style="height:{contentH}mm">
									{#each pageCards as card, i (card.id)}
										<div class="slot" class:marks={cutMarks} style="{position(i, isBack)};width:{size.width}mm;height:{size.height}mm">
											<CardFace
												side={isBack ? back : front}
												width={size.width}
												height={size.height}
												data={card}
												{institution}
												logo={profile.letterhead.logo ?? null}
											/>
										</div>
									{/each}
								</div>
							{/each}
						{/each}
					</PrintSheet>
				{/if}
			</div>
		</div>
	{/if}
</div>

<Dialog open={uidDialog} title="Impor UID Kartu RFID (CSV)" description="Satu baris per pemegang: NIS/NISN/NIP;UID_KARTU. UID akan dipetakan ke kartu aktif." onClose={() => (uidDialog = false)}>
	<div class="space-y-3">
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Daftar nomor induk dan UID</span>
			<textarea class="{controlClass} py-2 font-mono text-xs" rows="6" bind:value={uidCsvText} placeholder="2026070123;04A1B2C3D4&#10;198001012005011001;04E5F6A7B8"></textarea>
		</label>
		{#if uidError}<Banner tone="danger">{uidError}</Banner>{/if}
	</div>
	{#snippet footer()}
		<Button onclick={() => (uidDialog = false)}>Batal</Button>
		<Button variant="primary" icon="check" loading={uidBusy} onclick={importRfidUids}>Impor UID</Button>
	{/snippet}
</Dialog>

<style>
	.page {
		position: relative;
		break-after: page;
		overflow: hidden;
	}
	.page:last-child {
		break-after: auto;
	}
	.slot {
		position: absolute;
	}
	.slot.marks::before {
		content: "";
		position: absolute;
		inset: -1.5mm;
		pointer-events: none;
		background:
			linear-gradient(#000, #000) left top / 1.2mm 0.15mm no-repeat,
			linear-gradient(#000, #000) left top / 0.15mm 1.2mm no-repeat,
			linear-gradient(#000, #000) right top / 1.2mm 0.15mm no-repeat,
			linear-gradient(#000, #000) right top / 0.15mm 1.2mm no-repeat,
			linear-gradient(#000, #000) left bottom / 1.2mm 0.15mm no-repeat,
			linear-gradient(#000, #000) left bottom / 0.15mm 1.2mm no-repeat,
			linear-gradient(#000, #000) right bottom / 1.2mm 0.15mm no-repeat,
			linear-gradient(#000, #000) right bottom / 0.15mm 1.2mm no-repeat;
	}
</style>
