<script lang="ts">
// Bulk card printing: pick issued cards and a design, preview them laid out on the
// paper from Kop & cetak (ID card override), and print with cut marks. Backs are
// mirrored per row so double-sided printing lines up.
import { onMount } from "svelte";
import { session } from "#lib";
import { viewHref } from "../app/viewSlugs";
import { loadPrintProfile } from "../print/loadProfile";
import PrintSheet from "../print/PrintSheet.svelte";
import { defaultProfile, type PrintProfile, resolveLayout } from "../print/profile";
import { controlClass, fieldLabelClass, fieldLabelTextClass, searchClass } from "../shared/ui/form/control";
import { Banner, Button, EmptyState, Icon, PageHeader } from "../shared/ui/index";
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
interface PrintCard {
	id: string;
	template_id: string | null;
	holder_name: string;
	card_uid: string | null;
	qr_payload: string;
	valid_until: string | null;
	status: string;
	role: string;
	number: string | null;
	unit: string | null;
}
interface Template {
	id: string;
	name: string;
	size_code: string;
	front_json: unknown;
	back_json: unknown;
}

const MAX = 200;
let profile = $state<PrintProfile>(defaultProfile());
let cards = $state<CardRow[]>([]);
let cursor = $state<string | null>(null);
let templates = $state<Template[]>([]);
let templateId = $state("");
let selected = $state<Set<string>>(new Set());
let search = $state("");
let onlyActive = $state(true);
let withBack = $state(true);
let cutMarks = $state(true);
let gapMm = $state(4);
let printCards = $state<PrintCard[]>([]);
let loading = $state(true);
let preparing = $state(false);
let error = $state<string | null>(null);

const layout = $derived(resolveLayout(profile, "id_cards"));
const template = $derived(templates.find((t) => t.id === templateId) ?? null);
const front = $derived<CardSide>(normalizeSide(template?.front_json, defaultFront()));
const back = $derived<CardSide>(normalizeSide(template?.back_json, defaultBack()));
const size = $derived(cardSize(template?.size_code, front.orientation ?? "landscape"));
const visible = $derived(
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
		templates = tpl.data ?? [];
		templateId = templates[0]?.id ?? "";
		await loadCards();
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal memuat kartu.";
	} finally {
		loading = false;
	}
});

async function loadCards(more = false) {
	const query = `limit=100${more && cursor ? `&cursor=${encodeURIComponent(cursor)}` : ""}`;
	const res = await session.client.apiList<{ data: CardRow[]; next_cursor?: string | null }>("/id_cards", query);
	cards = more ? [...cards, ...(res.data ?? [])] : (res.data ?? []);
	cursor = res.next_cursor ?? null;
}

function toggle(id: string) {
	const next = new Set(selected);
	if (next.has(id)) next.delete(id);
	else if (next.size < MAX) next.add(id);
	selected = next;
}

function toggleAll() {
	const allOn = visible.every((c) => selected.has(c.id));
	const next = new Set(selected);
	for (const card of visible) {
		if (allOn) next.delete(card.id);
		else if (next.size < MAX) next.add(card.id);
	}
	selected = next;
}

async function prepare() {
	if (!selected.size) return;
	preparing = true;
	error = null;
	try {
		printCards = await session.client.api<PrintCard[]>(
			`/id_cards/print-data?ids=${[...selected].map(encodeURIComponent).join(",")}`,
		);
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal menyiapkan kartu.";
	} finally {
		preparing = false;
	}
}

/** Card position on its page; backs swap columns so they sit behind their fronts. */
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
		title="Cetak massal kartu"
		description="Pilih kartu yang sudah terbit dan desainnya, lalu cetak beberapa kartu per lembar lengkap dengan tanda potong. Ukuran kertas dan margin mengikuti Kop & cetak (jenis Kartu identitas)."
		icon="printer"
		crumbs={[
			{ label: "Admin", href: "/" },
			{ label: "Kartu Identitas", href: `/modules/${code}` },
			{ label: "Cetak massal" },
		]}
	>
		{#snippet actions()}
			<Button href={viewHref(code, "desainer")} icon="layout">Desainer kartu</Button>
			<Button variant="primary" icon="printer" onclick={() => window.print()} disabled={!printCards.length}>Cetak</Button>
		{/snippet}
	</PageHeader>

	{#if error}<Banner tone="danger" onDismiss={() => (error = null)}>{error}</Banner>{/if}

	{#if loading}
		<p class="text-sm text-slate-600">Memuat kartu…</p>
	{:else if !cards.length}
		<EmptyState icon="qr" title="Belum ada kartu terbit" description="Terbitkan kartu dari menu Kartu terbit, lalu kembali ke sini untuk mencetaknya.">
			{#snippet children()}
				<Button href={viewHref(code, "kartu")} icon="arrow-right">Buka Kartu terbit</Button>
			{/snippet}
		</EmptyState>
	{:else}
		<div class="grid gap-5 xl:grid-cols-[minmax(0,24rem)_minmax(0,1fr)]">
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
				<div class="grid grid-cols-2 gap-3">
					<label class="flex min-h-11 items-center gap-2 text-sm text-slate-800">
						<input type="checkbox" class="size-4 accent-teal-700" bind:checked={withBack} /> Cetak sisi belakang
					</label>
					<label class="flex min-h-11 items-center gap-2 text-sm text-slate-800">
						<input type="checkbox" class="size-4 accent-teal-700" bind:checked={cutMarks} /> Tanda potong
					</label>
					<label class="{fieldLabelClass} col-span-2">
						<span class="mb-1 block text-xs text-slate-600">Jarak antarkartu (mm)</span>
						<input class={controlClass} type="number" min="0" max="15" step="1" bind:value={gapMm} />
					</label>
				</div>
				<div class="relative">
					<Icon name="search" size={16} class="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-slate-400" />
					<input class={searchClass} type="search" placeholder="Cari nama atau UID" aria-label="Cari kartu" bind:value={search} />
				</div>
				<div class="flex flex-wrap items-center justify-between gap-2 text-sm">
					<label class="flex min-h-11 items-center gap-2 text-slate-800">
						<input type="checkbox" class="size-4 accent-teal-700" bind:checked={onlyActive} /> Hanya kartu aktif
					</label>
					<button type="button" class="min-h-11 rounded-md px-2 font-medium text-teal-800 hover:bg-teal-50" onclick={toggleAll}>
						{visible.length && visible.every((c) => selected.has(c.id)) ? "Batalkan semua" : "Pilih semua"}
					</button>
				</div>
				<ul class="max-h-80 divide-y divide-slate-100 overflow-y-auto rounded-lg border border-slate-200">
					{#each visible as card (card.id)}
						<li>
							<label class="flex min-h-12 cursor-pointer items-center gap-3 px-3 py-2 hover:bg-slate-50">
								<input type="checkbox" class="size-4 accent-teal-700" checked={selected.has(card.id)} onchange={() => toggle(card.id)} />
								<span class="min-w-0 flex-1">
									<span class="block truncate text-sm font-medium text-slate-900">{card.holder_name}</span>
									<span class="block text-xs text-slate-600">Versi {card.card_version} · terbit {dateText(card.issued_at)}{card.status !== "ACTIVE" ? " · dicabut" : ""}</span>
								</span>
							</label>
						</li>
					{:else}
						<li class="p-3 text-sm text-slate-600">Tidak ada kartu yang cocok.</li>
					{/each}
				</ul>
				{#if cursor}
					<Button size="sm" onclick={() => loadCards(true)}>Muat kartu lainnya</Button>
				{/if}
				<p class="text-xs text-slate-600">{selected.size} kartu dipilih (maksimal {MAX} sekali cetak) · {cols} × {rows} kartu per lembar.</p>
				<Button variant="primary" icon="eye" full onclick={prepare} loading={preparing} disabled={!selected.size}>Tampilkan pratinjau</Button>
			</section>

			<div class="min-w-0 space-y-2">
				{#if !printCards.length}
					<div class="grid min-h-60 place-items-center rounded-xl border border-dashed border-slate-300 p-6 text-center text-sm text-slate-600">
						Pilih kartu di samping lalu tekan "Tampilkan pratinjau".
					</div>
				{:else}
					<p class="text-xs text-slate-600">
						{printCards.length} kartu · {pages.length} lembar depan{withBack ? ` + ${pages.length} lembar belakang (cetak bolak-balik, balik pada sisi panjang)` : ""}.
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
	.slot.marks::before,
	.slot.marks::after {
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
	.slot.marks::after {
		display: none;
	}
</style>
