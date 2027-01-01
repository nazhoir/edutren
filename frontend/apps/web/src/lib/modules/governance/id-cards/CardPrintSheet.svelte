<script lang="ts">
// Bulk ID card generation (from DB members: students/employees) & multi-card sheet printing
// with crop marks, gap, mirrored backs, and the browser's own print or save as PDF.
import { onDestroy, onMount } from "svelte";
import { page } from "$app/state";
import { session } from "#lib";
import { homeCrumb } from "../../../app/shell/sessionNav";
import { viewHref } from "../../../app/viewSlugs";
import { loadPrintProfile } from "../../../print/loadProfile";
import PrintSheet from "../../../print/PrintSheet.svelte";
import { defaultProfile, PAPERS, type PaperCode, type PrintProfile, resolveLayout } from "../../../print/profile";
import { isoDate, num } from "../../../shared/core/format";
import { controlClass, fieldLabelClass, fieldLabelTextClass, searchClass } from "../../../shared/ui/form/control";
import { Banner, Button, confirmDialog, Dialog, EmptyState, Icon, PageHeader } from "../../../shared/ui/index";
import CardFace from "./CardFace.svelte";
import { type CardArea, cardPlace, designOf, missingParts, parseUids, sameSize, sheetGrid, type StoredDesign } from "./design";

const { code = "id_cards" }: { code?: string; viewKey?: string } = $props();

interface CardRow {
	id: string;
	holder_name: string;
	card_uid: string | null;
	card_version: number;
	status: string;
	issued_at: string;
	valid_until?: string | null;
	template_id?: string | null;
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
interface Template extends StoredDesign {
	name: string;
}

const MAX = 200;
const MEMBER_PAGE = 200;
const canWrite = $derived(
	!session.viewOnly("id_cards") &&
		(session.isSuperadmin || session.permissions.length === 0 || session.permissions.includes("HR_WRITE")),
);
let mode = $state<"issued" | "members">("issued");
let profile = $state<PrintProfile>(defaultProfile());
let cards = $state<CardRow[]>([]);
let cursor = $state<string | null>(null);
let candidates = $state<Candidate[]>([]);
let templates = $state<Template[]>([]);
/** The design new cards are issued with. */
let templateId = $state("");
/** The design to print issued cards with; empty = each card's own. */
let printTemplateId = $state("");
let selectedCards = $state<Set<string>>(new Set());
let selectedMembers = $state<Set<string>>(new Set());

let cardSearch = $state("");
let memberSearch = $state("");
let roleFilter = $state("ALL");
let unitFilter = $state("");
let validUntil = $state("");
let onlyActive = $state(true);
let withBack = $state(true);
let cutMarks = $state(true);
let gapMm = $state(4);

let printCards = $state<PrintCard[]>([]);
let loading = $state(true);
let preparing = $state(false);
let issuing = $state(false);
let error = $state<string | null>(null);
let notice = $state<string | null>(null);
let uidDialog = $state(false);
let uidCsvText = $state("");
let uidBusy = $state(false);
let uidError = $state("");
let uidProblems = $state<{ number: string; reason: string }[]>([]);

/** The printer stays the same, so its sheet is asked for once per device. */
const STORED = "edutren.card-sheet";
type Sheet = { paper: PaperCode; orientation: "portrait" | "landscape"; margin: number };
let sheet = $state<Partial<Sheet>>({});
/** What was picked here, over what the workspace saved earlier. */
const chosen = $derived(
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
	setSheet({ paper, orientation: "portrait", margin: 8 });
}
const designs = $derived(
	new Map(printCards.map((card) => [card.id, designOf(templates, printTemplateId || card.template_id)])),
);
/** One slot of the sheet: the largest card in the batch. */
const size = $derived.by(() => {
	const sizes = designs.size ? [...designs.values()].map((d) => d.size) : [designOf(templates, printTemplateId || templateId).size];
	return {
		width: Math.max(...sizes.map((s) => s.width)),
		height: Math.max(...sizes.map((s) => s.height)),
	};
});
/** A card printer feeds one blank card at a time: the paper is the card, edge to edge. */
const cardPrinter = $derived(chosen.paper === "CR80");
const layout = $derived(
	cardPrinter
		? {
				...chosen,
				orientation: size.height > size.width ? ("portrait" as const) : ("landscape" as const),
				widthMm: size.width,
				heightMm: size.height,
				margin: { top: 0, right: 0, bottom: 0, left: 0 },
			}
		: chosen,
);
const today = isoDate(new Date());
const area = $derived({
	width: layout.widthMm - layout.margin.left - layout.margin.right,
	height: layout.heightMm - layout.margin.top - layout.margin.bottom,
	gap: cardPrinter ? 0 : gapMm,
});
const grid = $derived(sheetGrid(size, area));
const cols = $derived(grid.cols);
const rows = $derived(grid.rows);
const mixed = $derived([...designs.values()].some((d) => !sameSize(d.size, size)));
/** Why these cards cannot go to the printer yet. */
const blocked = $derived(
	!printCards.length
		? "Tampilkan pratinjau kartu dulu"
		: !grid.fits
			? "Kartu tidak muat di kertas"
			: cardPrinter && mixed
				? "Ukuran kartunya berbeda-beda"
				: null,
);
const mm = (s: CardArea) => `${num(s.width)} × ${num(s.height)} mm`;
const designName = (id: string | null | undefined) =>
	(templates.find((t) => t.id === id) ?? templates.find((t) => t.is_default) ?? templates[0])?.name ?? "Desain contoh bawaan";
const usedDesigns = $derived([...new Set(printCards.map((card) => designName(printTemplateId || card.template_id)))]);
/** Parts of the design that stay empty, with the number of cards. */
const missing = $derived.by(() => {
	const count = new Map<string, number>();
	for (const card of printCards) {
		const design = designs.get(card.id);
		if (design) for (const part of missingParts(design, card, logo)) count.set(part, (count.get(part) ?? 0) + 1);
	}
	return [...count];
});
const perPage = $derived(cols * rows);
const pages = $derived.by(() => {
	const out: PrintCard[][] = [];
	for (let i = 0; i < printCards.length; i += perPage) out.push(printCards.slice(i, i + perPage));
	return out;
});
const institution = $derived(session.activeContext?.workspace_name ?? "");
const logo = $derived(profile.letterhead.logo ?? null);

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
		// The designer opens this screen for the design it shows, a card opens it for itself.
		const design = page.url.searchParams.get("desain");
		if (design && templates.some((tpl) => tpl.id === design)) printTemplateId = design;
		templateId = printTemplateId || ((templates.find((tpl) => tpl.is_default) ?? templates[0])?.id ?? "");
		const card = page.url.searchParams.get("kartu");
		if (card) selectedCards = new Set([card]);
		await Promise.all([loadCards(), loadCandidates(), card ? prepare([card]) : null]);
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal memuat data kartu.";
	} finally {
		loading = false;
	}
});

let timer: ReturnType<typeof setTimeout> | null = null;
onDestroy(() => {
	if (timer) clearTimeout(timer);
});
/** Waits until typing stops; an answer that arrives late never replaces a newer one. */
function searchSoon(load: () => Promise<void>) {
	if (timer) clearTimeout(timer);
	timer = setTimeout(() => void reload(load), 300);
}
async function reload(load: () => Promise<void>) {
	error = null;
	try {
		await load();
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal memuat data kartu.";
	}
}

let cardTurn = 0;
let memberTurn = 0;

async function loadCards(more = false) {
	cardTurn += 1;
	const turn = cardTurn;
	const params = new URLSearchParams({ limit: "100" });
	if (more && cursor) params.set("cursor", cursor);
	if (cardSearch.trim()) params.set("q", cardSearch.trim());
	if (onlyActive) params.set("status", "ACTIVE");
	const res = await session.client.apiList<{
		data: CardRow[];
		meta?: { next_cursor?: string | null };
		next_cursor?: string | null;
	}>("/id_cards", params.toString());
	if (turn !== cardTurn) return;
	cards = more ? [...cards, ...(res.data ?? [])] : (res.data ?? []);
	cursor = res.meta?.next_cursor ?? res.next_cursor ?? null;
}

async function loadCandidates() {
	memberTurn += 1;
	const turn = memberTurn;
	const params = new URLSearchParams();
	if (roleFilter !== "ALL") params.set("role", roleFilter);
	if (unitFilter.trim()) params.set("unit", unitFilter.trim());
	if (memberSearch.trim()) params.set("q", memberSearch.trim());
	params.set("limit", String(MEMBER_PAGE));
	const res = await session.client.api<Candidate[]>(`/id_cards/candidates?${params.toString()}`);
	if (turn === memberTurn) candidates = res ?? [];
}

function toggleSet(current: Set<string>, id: string): Set<string> {
	const next = new Set(current);
	if (next.has(id)) next.delete(id);
	else if (next.size < MAX) next.add(id);
	return next;
}

function toggleAllCards() {
	const allOn = cards.length > 0 && cards.every((c) => selectedCards.has(c.id));
	const next = new Set(selectedCards);
	for (const card of cards) {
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
	if (!selectedMembers.size || (validUntil && validUntil < today)) return;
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
		printTemplateId = "";
		await loadCards(false);
		await prepare(created.map((c) => c.id));
		selectedMembers = new Set();
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal menerbitkan kartu massal.";
	} finally {
		issuing = false;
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
	const { items, incomplete } = parseUids(uidCsvText);
	uidProblems = [];
	if (incomplete.length) {
		uidError = `Baris ${incomplete.slice(0, 10).join(", ")} belum lengkap. Tiap baris berisi nomor induk dan UID, dipisah titik koma.`;
		return;
	}
	if (!items.length || items.length > 500) {
		uidError = "Isi 1 sampai 500 baris berisi nomor induk dan UID, dipisah titik koma.";
		return;
	}
	uidBusy = true;
	uidError = "";
	try {
		const res = await session.client.apiWrite<{ updated: number; errors: { number: string; reason: string }[] }>("/id_cards/import-uids", {
			method: "POST",
			body: JSON.stringify({ items }),
		});
		notice = `${res.data?.updated ?? 0} kartu mendapat nomor chip.`;
		uidProblems = res.data?.errors ?? [];
		// Only the lines that still need work stay in the box.
		const failed = new Set(uidProblems.map((p) => p.number));
		uidCsvText = items
			.filter((i) => failed.has(i.number))
			.map((i) => `${i.number};${i.card_uid}`)
			.join("\n");
		uidDialog = uidProblems.length > 0;
		await loadCards(false);
	} catch (e) {
		uidError =
			e instanceof Error ? e.message : "Nomor chip kartu gagal diimpor.";
	} finally {
		uidBusy = false;
	}
}

function position(index: number, card: CardArea, back: boolean) {
	const at = cardPlace(index, card, size, area, back);
	return `left:${at.left}mm;top:${at.top}mm;width:${card.width}mm;height:${card.height}mm`;
}

function cardState(card: CardRow): string {
	if (card.status === "EXPIRED" || (card.status === "ACTIVE" && card.valid_until && card.valid_until < today)) return " · kedaluwarsa";
	return card.status === "ACTIVE" ? "" : " · dicabut";
}

const dateText = (value: string) => new Intl.DateTimeFormat("id-ID", { dateStyle: "medium" }).format(new Date(value));
</script>

<div class="space-y-4">
	<PageHeader
		title="Terbit &amp; cetak massal kartu"
		description="Terbitkan kartu langsung dari daftar siswa/pegawai atau pilih kartu yang sudah terbit untuk dicetak beberapa kartu per lembar dengan tanda potong."
		icon="printer"
		crumbs={[
			homeCrumb(),
			{ label: "Kartu Identitas", href: `/modules/${code}` },
			{ label: "Cetak massal" },
		]}
	>
		{#snippet actions()}
			{#if canWrite}
				<Button size="sm" icon="upload" onclick={() => { uidError = ""; uidProblems = []; uidDialog = true; }}>Impor nomor chip</Button>
				<Button size="sm" icon="clock" onclick={expireOverdueCards}>Tandai kedaluwarsa</Button>
			{/if}
			<Button size="sm" href={viewHref(code, "desainer")} icon="palette">Desainer kartu</Button>
			<Button size="sm" variant="primary" icon="printer" onclick={() => window.print()} reason={blocked}>Cetak / simpan PDF</Button>
		{/snippet}
	</PageHeader>

	{#if notice}<Banner tone="success" onDismiss={() => (notice = null)}>{notice}</Banner>{/if}
	{#if error}<Banner tone="danger" onDismiss={() => (error = null)}>{error}</Banner>{/if}

	<div class="flex gap-1 rounded-lg border border-slate-200 bg-white p-1 sm:w-fit" role="tablist">
		<button type="button" role="tab" aria-selected={mode === "issued"} class="min-h-10 rounded-md px-4 text-sm font-medium {mode === 'issued' ? 'bg-teal-800 text-white' : 'text-slate-700'}" onclick={() => (mode = "issued")}>Kartu terbit</button>
		{#if canWrite}<button type="button" role="tab" aria-selected={mode === "members"} class="min-h-10 rounded-md px-4 text-sm font-medium {mode === 'members' ? 'bg-teal-800 text-white' : 'text-slate-700'}" onclick={() => (mode = "members")}>Terbitkan dari daftar anggota</button>{/if}
	</div>

	{#if loading}
		<p class="text-sm text-slate-600">Memuat data...</p>
	{:else}
		<div class="grid gap-5 xl:grid-cols-[minmax(0,25rem)_minmax(0,1fr)]">
			<section class="min-w-0 space-y-3 rounded-xl border border-slate-200 bg-white p-4">
				{#if mode === "issued"}
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Desain kartu</span>
						<select class={controlClass} bind:value={printTemplateId}>
							<option value="">Sesuai desain saat kartu diterbitkan</option>
							{#each templates as tpl (tpl.id)}<option value={tpl.id}>{tpl.name}</option>{/each}
						</select>
					</label>
				{:else}
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Desain kartu baru</span>
						<select class={controlClass} bind:value={templateId}>
							{#if !templates.length}<option value="">Desain contoh bawaan</option>{/if}
							{#each templates as tpl (tpl.id)}<option value={tpl.id}>{tpl.name}</option>{/each}
						</select>
					</label>
				{/if}

				<div class="grid grid-cols-2 gap-2">
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Kertas printer</span>
						<select class={controlClass} value={layout.paper} onchange={(e) => setPaper(e.currentTarget.value as PaperCode)}>
							{#each Object.entries(PAPERS).filter(([key]) => key !== "CUSTOM" || layout.paper === "CUSTOM") as [key, paper] (key)}
								<option value={key}>{key === "CR80" ? "Printer kartu (seukuran kartunya)" : paper.label}</option>
							{/each}
						</select>
					</label>
					{#if !cardPrinter}
						<label class={fieldLabelClass}>
							<span class={fieldLabelTextClass}>Arah kertas</span>
							<select class={controlClass} value={layout.orientation} onchange={(e) => setSheet({ orientation: e.currentTarget.value as Sheet["orientation"] })}>
								<option value="portrait">Tegak</option>
								<option value="landscape">Mendatar</option>
							</select>
						</label>
					{/if}
				</div>
				<div class="grid grid-cols-2 gap-2 text-xs">
					<label class="flex min-h-9 items-center gap-2 text-slate-800"><input type="checkbox" class="size-4 accent-teal-800" bind:checked={withBack} /> Cetak sisi belakang</label>
					{#if !cardPrinter}
						<label class={fieldLabelClass}><span class="text-xs text-slate-600">Jarak dari tepi kertas (mm)</span><input class="{controlClass} h-9" type="number" min="0" max="50" value={layout.margin.top} onchange={(e) => { const margin = Math.min(50, Math.max(0, Number(e.currentTarget.value) || 0)); e.currentTarget.value = String(margin); setSheet({ margin }); }} /></label>
						<label class="flex min-h-9 items-center gap-2 text-slate-800"><input type="checkbox" class="size-4 accent-teal-800" bind:checked={cutMarks} /> Tanda potong</label>
						<label class={fieldLabelClass}><span class="text-xs text-slate-600">Jarak antarkartu (mm)</span><input class="{controlClass} h-9" type="number" min="0" max="15" value={gapMm} onchange={(e) => { gapMm = Math.min(15, Math.max(0, Number(e.currentTarget.value) || 0)); e.currentTarget.value = String(gapMm); }} /></label>
					{/if}
				</div>

				{#if mode === "issued"}
					<div class="relative">
						<Icon name="search" size={16} class="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-slate-400" />
						<input class={searchClass} type="search" placeholder="Cari nama atau nomor chip" aria-label="Cari kartu" bind:value={cardSearch} oninput={() => searchSoon(() => loadCards())} />
					</div>
					<div class="flex items-center justify-between text-xs">
						<label class="flex items-center gap-2"><input type="checkbox" class="accent-teal-800" bind:checked={onlyActive} onchange={() => reload(() => loadCards())} /> Hanya kartu aktif</label>
						<button type="button" class="min-h-10 px-2 font-medium text-teal-800 hover:underline sm:min-h-8" onclick={toggleAllCards}>
							{cards.length && cards.every((c) => selectedCards.has(c.id)) ? "Batalkan semua" : "Pilih semua"}
						</button>
					</div>
					<ul class="max-h-72 divide-y divide-slate-100 overflow-y-auto rounded-lg border border-slate-200">
						{#each cards as card (card.id)}
							<li>
								<label class="flex min-h-11 cursor-pointer items-center gap-3 px-3 py-1.5 hover:bg-slate-50">
									<input type="checkbox" class="size-4 accent-teal-800" checked={selectedCards.has(card.id)} onchange={() => (selectedCards = toggleSet(selectedCards, card.id))} />
									<span class="min-w-0 flex-1">
										<span class="block truncate text-sm font-medium text-slate-900">{card.holder_name}</span>
										<span class="block text-xs text-slate-600">Cetakan ke-{card.card_version} · {dateText(card.issued_at)}{cardState(card)} · {designName(card.template_id)}</span>
									</span>
								</label>
							</li>
						{:else}
							<li class="p-3 text-sm text-slate-600">Tidak ada kartu yang cocok.</li>
						{/each}
					</ul>
					{#if cursor}<Button size="sm" onclick={() => reload(() => loadCards(true))}>Muat lainnya</Button>{/if}
					<p class="text-xs text-slate-600">{selectedCards.size} dipilih (maksimal {MAX}) · {perPage === 1 ? "satu kartu per lembar" : `${cols} × ${rows} = ${perPage} kartu per lembar`}.</p>
					<Button variant="primary" icon="eye" full onclick={() => prepare([...selectedCards])} loading={preparing} reason={selectedCards.size ? null : "Pilih kartunya dulu"}>Tampilkan pratinjau</Button>
				{:else}
					<div class="grid grid-cols-2 gap-2">
						<select class="{controlClass} h-9 text-xs" bind:value={roleFilter} onchange={() => reload(loadCandidates)} aria-label="Filter peran">
							<option value="ALL">Semua kategori</option>
							<option value="STUDENT">Siswa / Mahasiswa</option>
							<option value="EMPLOYEE">Pegawai / Guru</option>
						</select>
						<input class="{controlClass} h-9 text-xs" placeholder="Kelas atau jabatan" aria-label="Saring kelas atau jabatan" bind:value={unitFilter} oninput={() => searchSoon(loadCandidates)} />
					</div>
					<input class="{controlClass} h-9 text-xs" type="search" placeholder="Cari nama atau NIS/NIP" aria-label="Cari anggota" bind:value={memberSearch} oninput={() => searchSoon(loadCandidates)} />
					<label class={fieldLabelClass}>
						<span class="text-xs text-slate-600">Masa berlaku kartu baru (opsional)</span>
						<input class="{controlClass} h-9 text-xs" type="date" min={today} bind:value={validUntil} />
						<span class="mt-1 block text-[11px] text-slate-600">Kosongkan bila kartu berlaku selama pemegangnya aktif.</span>
					</label>
					<div class="flex items-center justify-between text-xs">
						<span class="text-slate-600">{candidates.length >= MEMBER_PAGE ? `${MEMBER_PAGE} anggota pertama; persempit dengan pencarian` : `${candidates.length} anggota`} · {selectedMembers.size} dipilih</span>
						<button type="button" class="min-h-10 px-2 font-medium text-teal-800 hover:underline sm:min-h-8" onclick={toggleAllMembers}>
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
					<Button variant="primary" icon="plus" full onclick={bulkIssueAndPreview} loading={issuing} reason={!selectedMembers.size ? "Pilih anggota dulu" : validUntil && validUntil < today ? "Masa berlaku tidak boleh sebelum hari ini" : null}>
						Terbitkan {selectedMembers.size || ""} kartu &amp; siapkan cetak
					</Button>
				{/if}
			</section>

			<div class="min-w-0 space-y-2">
				{#if !printCards.length}
					<EmptyState icon="printer" title="Belum ada pratinjau lembar cetak" description="Pilih kartu terbit atau terbitkan massal dari daftar anggota untuk melihat susunannya di lembar cetak." />
				{:else}
					<p class="text-xs text-slate-600">
						{printCards.length} kartu · {mixed ? "beberapa ukuran" : mm(size)} · {usedDesigns.length > 1 ? `${usedDesigns.length} desain` : usedDesigns[0]}{perPage > 1 ? ` · ${perPage} kartu per lembar` : ""} · {pages.length} lembar depan{withBack ? ` + ${pages.length} lembar belakang (cetak bolak-balik, balik di sisi ${layout.widthMm > layout.heightMm ? "pendek" : "panjang"})` : ""}.
					</p>
					{#if !grid.fits}
						<Banner tone="danger">Kartu {mm(size)} tidak muat di area cetak. Pilih kertas yang lebih besar, ubah arahnya, atau kecilkan jarak dari tepinya.</Banner>
					{:else if cardPrinter && mixed}
						<Banner tone="danger">Kartu yang dipilih punya ukuran berbeda. Pilih satu desain, atau cetak kartu per ukuran.</Banner>
					{/if}
					{#if missing.length}
						<Banner tone="warning">Belum terisi di desain: {missing.map(([part, count]) => `${part} (${count} kartu)`).join(", ")}. Bagian itu tercetak kosong.</Banner>
					{/if}
					<p class="text-xs text-slate-600">
						Di jendela cetak, pilih skala 100% atau "Ukuran sebenarnya", bukan "Sesuaikan ke halaman". {cardPrinter ? `Ukuran kertas di printer juga harus ${mm(size)}.` : ""}
					</p>
					<PrintSheet {layout} letterhead={false} label="Pratinjau lembar kartu">
						{#each pages as pageCards, p (p)}
							{#each withBack ? [false, true] : [false] as isBack (isBack)}
								<div class="page" style="width:{area.width}mm;height:{area.height}mm">
									{#each pageCards as card, i (card.id)}
										{@const design = designs.get(card.id) ?? designOf(templates, null)}
										<div class="slot" class:marks={cutMarks && !cardPrinter} style={position(i, design.size, isBack)}>
											<CardFace
												side={isBack ? design.back : design.front}
												width={design.size.width}
												height={design.size.height}
												data={card}
												{institution}
												{logo}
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

<Dialog open={uidDialog} title="Impor nomor chip kartu (UID)" description="Satu baris per pemegang: NIS, NISN, atau NIP, lalu titik koma, lalu UID chip. UID dipasang ke kartu aktif pemegangnya." onClose={() => (uidDialog = false)}>
	<div class="space-y-3">
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Nomor induk dan UID</span>
			<textarea class="{controlClass} py-2 font-mono text-xs" rows="6" bind:value={uidCsvText} placeholder="2026070123;04A1B2C3D4&#10;198001012005011001;04E5F6A7B8"></textarea>
		</label>
		{#if uidError}<Banner tone="danger">{uidError}</Banner>{/if}
		{#if uidProblems.length}
			<div role="status" class="rounded-lg border border-amber-300 bg-amber-50 p-3 text-sm text-amber-900">
				<p class="font-medium">{uidProblems.length} baris belum terpasang</p>
				<ul class="mt-1 max-h-40 list-disc overflow-y-auto pl-5 text-xs">
					{#each uidProblems as p, i (i)}<li>{p.number}: {p.reason}</li>{/each}
				</ul>
			</div>
		{/if}
	</div>
	{#snippet footer()}
		<Button onclick={() => (uidDialog = false)}>Tutup</Button>
		<Button variant="primary" icon="check" loading={uidBusy} onclick={importRfidUids}>Pasang</Button>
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
