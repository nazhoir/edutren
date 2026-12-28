<script lang="ts">
// ID Card Builder 3-pane Studio (desktop-first with mobile tabs):
// Left: Elements, Dynamic Member Variables, Templates (CRUD/duplicate/favorite/default), Assets
// Center: Toolbar (Undo/Redo, Grid/Snap, Guides, Zoom, Front/Back, Save) + Interactive Canvas
// Right: Contextual Inspector (card size/custom mm/bg, selected element transform/style/QR/barcode)
import { onMount } from "svelte";
import { session } from "#lib";
import { homeCrumb } from "../../../app/shell/sessionNav";
import { viewHref } from "../../../app/viewSlugs";
import { loadPrintProfile } from "../../../print/loadProfile";
import { controlClass, fieldLabelClass, fieldLabelTextClass } from "../../../shared/ui/form/control";
import { Banner, Button, confirmDialog, EmptyState, Icon, PageHeader } from "../../../shared/ui/index";
import CardFace from "./CardFace.svelte";
import {
	CARD_CATEGORIES,
	CARD_FIELDS,
	CARD_SIZES,
	type CardElement,
	type CardField,
	type CardSide,
	type CardSizeCode,
	cardSize,
	defaultBack,
	defaultFront,
	ELEMENT_LABELS,
	type ElementType,
	newElementId,
	normalizeSide,
} from "./design";

const { code = "id_cards" }: { code?: string; viewKey?: string; portal?: boolean } = $props();

interface Template {
	id: string;
	name: string;
	size_code: string;
	category?: string;
	description?: string | null;
	width_mm?: number | null;
	height_mm?: number | null;
	is_default?: boolean;
	is_favorite?: boolean;
	access_role?: string | null;
	show_photo_on_verify?: boolean;
	front_json: unknown;
	back_json: unknown;
}

interface CardAsset {
	id: string;
	kind: "LOGO" | "BACKGROUND" | "SIGNATURE" | "STAMP" | "DECORATION";
	name: string;
	mime_type: string;
	data_url: string;
}

const MM = 96 / 25.4;
const canWrite = $derived(
	!session.viewOnly("id_cards") &&
		(session.isSuperadmin || session.permissions.length === 0 || session.permissions.includes("HR_WRITE")),
);

let templates = $state<Template[]>([]);
let assets = $state<CardAsset[]>([]);
let templateId = $state("");
let name = $state("");
let category = $state("GENERAL");
let description = $state("");
let accessRole = $state("");
let showPhotoOnVerify = $state(true);
let isDefault = $state(false);
let isFavorite = $state(false);
let sizeCode = $state<CardSizeCode>("CR80");
let customWidthMm = $state(85.6);
let customHeightMm = $state(54);
let front = $state<CardSide>(defaultFront());
let back = $state<CardSide>(defaultBack());
let sideKey = $state<"front" | "back">("front");
let selectedId = $state<string | null>(null);
let logo = $state<string | null>(null);

let loading = $state(true);
let saving = $state(false);
let error = $state<string | null>(null);
let notice = $state<string | null>(null);
let savedJson = $state("");
let canvasWidth = $state(0);
let newName = $state("");
let leftTab = $state<"elemen" | "variabel" | "templat" | "aset">("elemen");
let mobilePane = $state<"panel" | "canvas" | "props">("canvas");
let showGrid = $state(true);
let snapToGrid = $state(true);
let zoom = $state(1);
let guideX = $state<number | null>(null);
let guideY = $state<number | null>(null);
let assetKind = $state<CardAsset["kind"]>("LOGO");

let undoStack = $state<string[]>([]);
let redoStack = $state<string[]>([]);

const orientation = $derived(front.orientation ?? "landscape");
const size = $derived(cardSize(sizeCode, orientation, customWidthMm, customHeightMm));
const side = $derived(sideKey === "front" ? front : back);
const selected = $derived(side.elements.find((e) => e.id === selectedId) ?? null);
const autoScale = $derived(canvasWidth > 0 ? Math.min(4.8, (canvasWidth - 20) / (size.width * MM)) : 3);
const scale = $derived(Math.max(1, autoScale * zoom));
const institution = $derived(session.activeContext?.workspace_name ?? "");
const currentJson = $derived(
	JSON.stringify({ name, sizeCode, category, description, customWidthMm, customHeightMm, showPhotoOnVerify, isDefault, isFavorite, accessRole, front, back }),
);
const dirty = $derived(Boolean(templateId) && currentJson !== savedJson);

function snapshot() {
	return JSON.stringify({ front, back });
}

function recordUndo() {
	undoStack = [...undoStack.slice(-29), snapshot()];
	redoStack = [];
}

function undo() {
	if (!undoStack.length) return;
	const prev = undoStack[undoStack.length - 1];
	undoStack = undoStack.slice(0, -1);
	redoStack = [...redoStack, snapshot()];
	const parsed = JSON.parse(prev);
	front = parsed.front;
	back = parsed.back;
}

function redo() {
	if (!redoStack.length) return;
	const next = redoStack[redoStack.length - 1];
	redoStack = redoStack.slice(0, -1);
	undoStack = [...undoStack, snapshot()];
	const parsed = JSON.parse(next);
	front = parsed.front;
	back = parsed.back;
}

onMount(async () => {
	try {
		const [profile, res, assetRes] = await Promise.all([
			loadPrintProfile(),
			session.client.apiList<{ data: Template[] }>("/id_cards/templates", "limit=100"),
			session.client.api<CardAsset[]>("/id_cards/assets").catch(() => [] as CardAsset[]),
		]);
		logo = profile.letterhead.logo ?? null;
		templates = res.data ?? [];
		assets = assetRes ?? [];
		const def = templates.find((t) => t.is_default) ?? templates[0];
		if (def) selectTemplate(def.id);
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal memuat studio kartu.";
	} finally {
		loading = false;
	}
});

function selectTemplate(id: string) {
	const tpl = templates.find((t) => t.id === id);
	if (!tpl) return;
	templateId = tpl.id;
	name = tpl.name;
	category = tpl.category ?? "GENERAL";
	description = tpl.description ?? "";
	accessRole = tpl.access_role ?? "";
	showPhotoOnVerify = tpl.show_photo_on_verify !== false;
	isDefault = Boolean(tpl.is_default);
	isFavorite = Boolean(tpl.is_favorite);
	sizeCode = (tpl.size_code in CARD_SIZES ? tpl.size_code : "CR80") as CardSizeCode;
	customWidthMm = tpl.width_mm ?? 85.6;
	customHeightMm = tpl.height_mm ?? 54;
	front = normalizeSide(tpl.front_json, defaultFront());
	back = normalizeSide(tpl.back_json, defaultBack());
	selectedId = null;
	undoStack = [];
	redoStack = [];
	savedJson = JSON.stringify({ name, sizeCode, category, description, customWidthMm, customHeightMm, showPhotoOnVerify, isDefault, isFavorite, accessRole, front, back });
}

async function createTemplate() {
	const title = newName.trim();
	if (!title) {
		error = "Isi nama templat baru terlebih dahulu.";
		return;
	}
	error = null;
	try {
		const f = defaultFront();
		const b = defaultBack();
		const res = await session.client.apiWrite<{ id: string }>("/id_cards/templates", {
			method: "POST",
			body: JSON.stringify({
				name: title,
				size_code: "CR80",
				category,
				front_json: f,
				back_json: b,
			}),
		});
		const tpl: Template = { id: res.data.id, name: title, size_code: "CR80", category, front_json: f, back_json: b };
		templates = [...templates, tpl].sort((a, b) => a.name.localeCompare(b.name));
		newName = "";
		selectTemplate(tpl.id);
		notice = `Desain "${title}" dibuat. Atur elemen lalu simpan.`;
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal membuat desain.";
	}
}

async function save() {
	if (!templateId) return;
	saving = true;
	error = null;
	notice = null;
	try {
		const payload = {
			name: name.trim(),
			size_code: sizeCode,
			category,
			description: description.trim() || null,
			width_mm: sizeCode === "CUSTOM" ? customWidthMm : null,
			height_mm: sizeCode === "CUSTOM" ? customHeightMm : null,
			is_default: isDefault,
			is_favorite: isFavorite,
			access_role: accessRole.trim() || null,
			show_photo_on_verify: showPhotoOnVerify,
			front_json: front,
			back_json: back,
		};
		const res = await session.client.apiWrite<Template>(`/id_cards/templates/${encodeURIComponent(templateId)}`, {
			method: "PATCH",
			body: JSON.stringify(payload),
		});
		savedJson = currentJson;
		templates = templates.map((t) => (t.id === templateId ? res.data : t));
		notice = "Desain kartu tersimpan.";
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal menyimpan desain.";
	} finally {
		saving = false;
	}
}

async function duplicateTemplate(id: string) {
	error = null;
	try {
		const res = await session.client.apiWrite<Template>(`/id_cards/templates/${encodeURIComponent(id)}/duplicate`, {
			method: "POST",
			body: JSON.stringify({}),
		});
		templates = [...templates, res.data];
		selectTemplate(res.data.id);
		notice = `Templat "${res.data.name}" diduplikasi.`;
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal menduplikasi templat.";
	}
}

async function deleteTemplate(id: string) {
	if (!(await confirmDialog({ title: "Hapus templat kartu?", message: "Kartu yang sudah diterbitkan tidak berubah." }))) return;
	error = null;
	try {
		await session.client.apiWrite(`/id_cards/templates/${encodeURIComponent(id)}`, { method: "DELETE" });
		templates = templates.filter((t) => t.id !== id);
		if (templateId === id) {
			templateId = "";
			if (templates[0]) selectTemplate(templates[0].id);
		}
		notice = "Templat kartu dihapus.";
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal menghapus templat.";
	}
}

function updateSide(next: CardSide) {
	if (sideKey === "front") front = next;
	else back = next;
}

function updateSelected(patch: Partial<CardElement>, pushHistory = false) {
	if (!selected) return;
	if (pushHistory) recordUndo();
	updateSide({
		...side,
		elements: side.elements.map((e) => (e.id === selected.id ? { ...e, ...patch } : e)),
	});
}

function addElement(type: ElementType, field?: CardField, src?: string) {
	if (!templateId) return;
	recordUndo();
	const defaults: Record<ElementType, { w: number; h: number }> = {
		text: { w: 38, h: 6 },
		field: { w: 38, h: 5 },
		qr: { w: 16, h: 16 },
		barcode: { w: 36, h: 9 },
		logo: { w: 11, h: 11 },
		photo: { w: 19, h: 25 },
		signature: { w: 22, h: 10 },
		stamp: { w: 16, h: 16 },
		image: { w: 20, h: 15 },
		rect: { w: 30, h: 6 },
		circle: { w: 14, h: 14 },
		line: { w: 40, h: 0.6 },
	};
	const base: CardElement = {
		id: newElementId(),
		type,
		x: 5,
		y: 5,
		w: defaults[type].w,
		h: defaults[type].h,
		size_pt: 8,
		color: "#13241d",
		align: "left",
		opacity: 1,
		rotation: 0,
		locked: false,
	};
	if (type === "text") base.text = "Teks baru";
	if (type === "field") base.field = field ?? "holder_name";
	if (type === "rect" || type === "circle" || type === "line") base.fill = "#0b6b4e";
	if (type === "qr") base.qr_ecc = "M";
	if (type === "barcode") {
		base.barcode_field = "number";
		base.barcode_show_text = true;
	}
	if (src) base.src = src;
	updateSide({ ...side, elements: [...side.elements, base] });
	selectedId = base.id;
}

function duplicateSelected() {
	if (!selected) return;
	recordUndo();
	const copy: CardElement = { ...selected, id: newElementId(), x: selected.x + 2, y: selected.y + 2, locked: false };
	updateSide({ ...side, elements: [...side.elements, copy] });
	selectedId = copy.id;
}

function removeSelected() {
	if (!selected || selected.locked) return;
	recordUndo();
	updateSide({ ...side, elements: side.elements.filter((e) => e.id !== selected.id) });
	selectedId = null;
}

function reorder(mode: "front" | "back" | "up" | "down") {
	if (!selected) return;
	recordUndo();
	const list = [...side.elements];
	const at = list.findIndex((e) => e.id === selected.id);
	const [item] = list.splice(at, 1);
	if (mode === "front") list.push(item);
	else if (mode === "back") list.unshift(item);
	else if (mode === "up") list.splice(Math.min(list.length, at + 1), 0, item);
	else list.splice(Math.max(0, at - 1), 0, item);
	updateSide({ ...side, elements: list });
}

async function resetSide() {
	if (!(await confirmDialog({ title: "Pakai desain contoh?", message: "Desain pada sisi ini akan diganti.", confirmLabel: "Ganti desain" }))) return;
	recordUndo();
	updateSide(sideKey === "front" ? { ...defaultFront(), orientation } : defaultBack());
	selectedId = null;
}

const round = (n: number) => Math.round(n * 10) / 10;
const snap = (n: number) => (snapToGrid ? Math.round(n) : round(n));

function pick(id: string, event: PointerEvent) {
	selectedId = id;
	if (!canWrite) return;
	const el = side.elements.find((e) => e.id === id);
	if (!el || el.locked) return;
	const startX = event.clientX;
	const startY = event.clientY;
	const origin = { x: el.x, y: el.y, w: el.w, h: el.h };
	const target = event.currentTarget as HTMLElement;
	const rect = target.getBoundingClientRect();
	const resizing = event.clientX > rect.right - 14 && event.clientY > rect.bottom - 14;
	target.setPointerCapture(event.pointerId);
	recordUndo();

	const move = (e: PointerEvent) => {
		const dx = (e.clientX - startX) / (scale * MM);
		const dy = (e.clientY - startY) / (scale * MM);
		if (resizing) {
			guideX = null;
			guideY = null;
			updateSelected({
				w: round(Math.max(2, snap(origin.w + dx))),
				h: round(Math.max(0.4, snap(origin.h + dy))),
			});
		} else {
			let nx = snap(Math.min(size.width - 1, Math.max(-origin.w + 1, origin.x + dx)));
			let ny = snap(Math.min(size.height - 1, Math.max(-origin.h + 1, origin.y + dy)));
			// Center alignment guides
			const cx = size.width / 2;
			const cy = size.height / 2;
			if (Math.abs(nx + origin.w / 2 - cx) < 1.2) {
				nx = round(cx - origin.w / 2);
				guideX = cx;
			} else {
				guideX = null;
			}
			if (Math.abs(ny + origin.h / 2 - cy) < 1.2) {
				ny = round(cy - origin.h / 2);
				guideY = cy;
			} else {
				guideY = null;
			}
			updateSelected({ x: nx, y: ny });
		}
	};
	const up = () => {
		guideX = null;
		guideY = null;
		target.removeEventListener("pointermove", move);
		target.removeEventListener("pointerup", up);
		target.removeEventListener("pointercancel", up);
	};
	target.addEventListener("pointermove", move);
	target.addEventListener("pointerup", up);
	target.addEventListener("pointercancel", up);
}

function onCanvasKey(event: KeyboardEvent) {
	if (!selected || !canWrite || selected.locked) return;
	const step = event.shiftKey ? 2 : 0.5;
	const moves: Record<string, [number, number]> = {
		ArrowLeft: [-step, 0],
		ArrowRight: [step, 0],
		ArrowUp: [0, -step],
		ArrowDown: [0, step],
	};
	const delta = moves[event.key];
	if (delta) {
		event.preventDefault();
		updateSelected({ x: round(selected.x + delta[0]), y: round(selected.y + delta[1]) }, true);
	} else if (event.key === "Delete" || event.key === "Backspace") {
		event.preventDefault();
		removeSelected();
	}
}

async function uploadAsset(event: Event, kind: CardAsset["kind"], apply?: (url: string) => void) {
	const input = event.currentTarget as HTMLInputElement;
	const file = input.files?.[0];
	input.value = "";
	if (!file) return;
	if (!["image/png", "image/jpeg", "image/webp", "image/svg+xml"].includes(file.type)) {
		error = "Format berkas harus PNG, JPG, WebP, atau SVG.";
		return;
	}
	if (file.size > 512 * 1024) {
		error = "Ukuran berkas maksimal 512 KB.";
		return;
	}
	const dataUrl = await new Promise<string>((resolve, reject) => {
		const r = new FileReader();
		r.onload = () => resolve(String(r.result));
		r.onerror = () => reject(new Error("Gagal membaca berkas."));
		r.readAsDataURL(file);
	});
	try {
		const res = await session.client.apiWrite<CardAsset>("/id_cards/assets", {
			method: "POST",
			body: JSON.stringify({
				kind,
				name: file.name.slice(0, 120),
				mime_type: file.type,
				data_base64: dataUrl,
			}),
		});
		assets = [res.data, ...assets];
		apply?.(res.data.data_url);
		notice = `Aset "${res.data.name}" tersimpan.`;
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal mengunggah aset.";
	}
}

async function deleteAsset(id: string) {
	if (!(await confirmDialog({ title: "Hapus gambar ini?", message: "Gambar tidak lagi tersedia untuk desain kartu." }))) return;
	try {
		await session.client.apiWrite(`/id_cards/assets/${encodeURIComponent(id)}`, { method: "DELETE" });
		assets = assets.filter((a) => a.id !== id);
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal menghapus aset.";
	}
}

function num(value: string, fallback: number): number {
	const n = Number(value.replace(",", "."));
	return Number.isFinite(n) ? n : fallback;
}
</script>

<div class="space-y-3">
	<PageHeader
		title="Studio Desainer ID Card"
		description="Rancang kartu identitas depan & belakang dengan drag-and-drop, barcode Code 128, QR verifikasi, snap grid, rotasi, dan aset transparan."
		icon="layout"
		crumbs={[
			homeCrumb(),
			{ label: "Kartu Identitas", href: `/modules/${code}` },
			{ label: "Studio Desain" },
		]}
	>
		{#snippet actions()}
			<Button size="sm" icon="rotate-ccw" onclick={undo} disabled={!canWrite || !undoStack.length}>Undo</Button>
			<Button size="sm" icon="rotate-cw" onclick={redo} disabled={!canWrite || !redoStack.length}>Redo</Button>
			<Button size="sm" href={viewHref(code, "cetak-massal")} icon="printer">Terbit &amp; Cetak Massal</Button>
			{#if canWrite}
				<Button size="sm" variant="primary" icon="check" onclick={save} loading={saving} disabled={!dirty}>Simpan desain</Button>
			{/if}
		{/snippet}
	</PageHeader>

	{#if notice}<Banner tone="success" onDismiss={() => (notice = null)}>{notice}</Banner>{/if}
	{#if error}<Banner tone="danger" onDismiss={() => (error = null)}>{error}</Banner>{/if}

	{#if loading}
		<p class="text-sm text-slate-600">Memuat studio kartu...</p>
	{:else}
		<div class="flex gap-1 rounded-lg border border-slate-200 bg-white p-1 xl:hidden" role="tablist">
			{#each [["panel", "Panel"], ["canvas", "Kanvas"], ["props", "Properti"]] as [k, lbl] (k)}
				<button type="button" role="tab" aria-selected={mobilePane === k} class="min-h-11 flex-1 rounded-md text-sm font-medium {mobilePane === k ? 'bg-teal-800 text-white' : 'text-slate-700'}" onclick={() => (mobilePane = k as typeof mobilePane)}>{lbl}</button>
			{/each}
		</div>

		<div class="grid gap-4 xl:grid-cols-[17rem_minmax(0,1fr)_19rem]">
			<!-- LEFT PANE -->
			<aside class="min-w-0 space-y-3 rounded-xl border border-slate-200 bg-white p-3 {mobilePane === 'panel' ? '' : 'hidden'} xl:block">
				<div class="grid grid-cols-4 gap-1" role="tablist" aria-label="Panel kartu">
					{#each [["elemen", "Elemen"], ["variabel", "Data"], ["templat", "Templat"], ["aset", "Aset"]] as [k, lbl] (k)}
						<button type="button" role="tab" aria-selected={leftTab === k} class="min-h-9 rounded-md px-1 text-[11px] font-medium {leftTab === k ? 'bg-teal-800 text-white' : 'bg-slate-50 text-slate-700 hover:bg-slate-100'}" onclick={() => (leftTab = k as typeof leftTab)}>{lbl}</button>
					{/each}
				</div>

				{#if leftTab === "elemen"}
					<div class="grid grid-cols-2 gap-1.5">
						{#each Object.entries(ELEMENT_LABELS) as [t, lbl] (t)}
							<button type="button" class="min-h-9 rounded-md border border-slate-200 px-2 text-left text-[11px] font-medium text-slate-800 hover:border-teal-700 hover:bg-teal-50 disabled:opacity-40" disabled={!canWrite || !templateId} onclick={() => addElement(t as ElementType)}>
								+ {lbl}
							</button>
						{/each}
					</div>
				{:else if leftTab === "variabel"}
					<div class="space-y-1.5">
						<p class="text-[11px] text-slate-600">Klik untuk menambahkan data dinamis anggota:</p>
						{#each Object.entries(CARD_FIELDS) as [key, info] (key)}
							<button type="button" class="w-full rounded-md border border-slate-200 px-2.5 py-2 text-left text-xs hover:border-teal-700 hover:bg-teal-50 disabled:opacity-40" disabled={!canWrite || !templateId} onclick={() => addElement("field", key as CardField)}>
								<div class="font-medium text-slate-800">{info.label}</div>
								<div class="text-[10px] text-slate-500">Contoh: {info.sample}</div>
							</button>
						{/each}
					</div>
				{:else if leftTab === "templat"}
					<div class="space-y-2">
						{#if canWrite}
							<div class="flex gap-1">
								<input class="{controlClass} h-9 flex-1 text-xs" placeholder="Nama templat baru..." bind:value={newName} />
								<Button size="sm" icon="plus" onclick={createTemplate}>Buat</Button>
							</div>
						{/if}
						<ul class="max-h-80 space-y-1.5 overflow-y-auto">
							{#each templates as tpl (tpl.id)}
								<li class="rounded-lg border p-2 text-xs {templateId === tpl.id ? 'border-teal-800 bg-teal-50' : 'border-slate-200'}">
									<div class="flex items-start justify-between gap-1">
										<button type="button" class="min-w-0 flex-1 text-left font-semibold text-slate-900" onclick={() => selectTemplate(tpl.id)}>
											{tpl.is_favorite ? "★ " : ""}{tpl.name}
										</button>
										{#if canWrite}
											<div class="flex shrink-0 gap-0.5">
												<button type="button" class="rounded p-1 hover:bg-white" title="Duplikasi" aria-label="Duplikasi {tpl.name}" onclick={() => duplicateTemplate(tpl.id)}><Icon name="copy" size={12} /></button>
												<button type="button" class="rounded p-1 text-red-600 hover:bg-red-50" title="Hapus" aria-label="Hapus {tpl.name}" onclick={() => deleteTemplate(tpl.id)}><Icon name="x" size={12} /></button>
											</div>
										{/if}
									</div>
									<div class="text-[10px] text-slate-500">{tpl.size_code} · {tpl.category ?? "GENERAL"}{tpl.is_default ? " · Default" : ""}</div>
								</li>
							{:else}
								<li class="p-2 text-xs text-slate-500">Belum ada templat tersimpan.</li>
							{/each}
						</ul>
					</div>
				{:else if leftTab === "aset"}
					<div class="space-y-2">
						<select class="{controlClass} h-9 text-xs" bind:value={assetKind} aria-label="Jenis aset kartu">
							<option value="LOGO">Logo</option>
							<option value="BACKGROUND">Latar belakang</option>
							<option value="SIGNATURE">Tanda tangan</option>
							<option value="STAMP">Stempel</option>
							<option value="DECORATION">Gambar dekorasi</option>
						</select>
						{#if canWrite}
							<label class="flex min-h-9 cursor-pointer items-center justify-center gap-1.5 rounded-md border border-dashed border-slate-300 bg-slate-50 text-xs font-medium text-slate-700 hover:bg-slate-100">
								<Icon name="upload" size={14} /> Unggah PNG/JPG/WebP/SVG
								<input type="file" accept="image/png,image/jpeg,image/webp,image/svg+xml" class="sr-only" onchange={(e) => uploadAsset(e, assetKind)} />
							</label>
						{/if}
						<ul class="max-h-72 space-y-1.5 overflow-y-auto">
							{#each assets as asset (asset.id)}
								<li class="flex items-center gap-2 rounded-md border border-slate-200 p-1.5 text-xs">
									<img src={asset.data_url} alt={asset.name} class="size-9 rounded bg-slate-50 object-contain" />
									<div class="min-w-0 flex-1">
										<div class="truncate font-medium">{asset.name}</div>
										<div class="flex flex-wrap gap-1 text-[10px]">
											{#if asset.kind === "BACKGROUND"}
												<button type="button" class="text-teal-800 underline" disabled={!canWrite || !templateId} onclick={() => { recordUndo(); updateSide({ ...side, bg_image: asset.data_url }); }}>Pakai latar</button>
											{:else if asset.kind === "SIGNATURE"}
												<button type="button" class="text-teal-800 underline" disabled={!canWrite || !templateId} onclick={() => addElement("signature", undefined, asset.data_url)}>Sisipkan</button>
											{:else if asset.kind === "STAMP"}
												<button type="button" class="text-teal-800 underline" disabled={!canWrite || !templateId} onclick={() => addElement("stamp", undefined, asset.data_url)}>Sisipkan</button>
											{:else}
												<button type="button" class="text-teal-800 underline" disabled={!canWrite || !templateId} onclick={() => addElement("image", undefined, asset.data_url)}>Sisipkan</button>
											{/if}
										</div>
									</div>
									{#if canWrite}
										<button type="button" class="p-1 text-red-600" aria-label="Hapus {asset.name}" onclick={() => deleteAsset(asset.id)}>×</button>
									{/if}
								</li>
							{:else}
								<li class="p-2 text-xs text-slate-500">Belum ada aset kartu.</li>
							{/each}
						</ul>
					</div>
				{/if}
			</aside>

			<!-- CENTER PANE -->
			<main class="min-w-0 space-y-3 {mobilePane === 'canvas' ? '' : 'hidden'} xl:block">
				{#if !templateId}
					<EmptyState icon="layout" title="Pilih atau buat templat kartu" description="Buat desain pertama di panel Templat untuk mulai merancang kartu depan & belakang." />
				{:else}
					<div class="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-slate-200 bg-white px-3 py-2">
						<div class="flex gap-1 rounded-lg bg-slate-100 p-0.5" role="tablist" aria-label="Sisi kartu">
							{#each [["front", "Depan"], ["back", "Belakang"]] as [k, lbl] (k)}
								<button type="button" role="tab" aria-selected={sideKey === k} class="min-h-9 rounded-md px-3 text-xs font-medium {sideKey === k ? 'bg-teal-800 text-white' : 'text-slate-700'}" onclick={() => { sideKey = k as "front" | "back"; selectedId = null; }}>{lbl}</button>
							{/each}
						</div>
						<div class="flex flex-wrap items-center gap-2 text-xs text-slate-700">
							<label class="flex items-center gap-1"><input type="checkbox" class="accent-teal-800" bind:checked={showGrid} /> Grid</label>
							<label class="flex items-center gap-1"><input type="checkbox" class="accent-teal-800" bind:checked={snapToGrid} /> Snap</label>
							<button type="button" class="rounded px-2 py-1 hover:bg-slate-100" aria-label="Perkecil" onclick={() => (zoom = Math.max(0.5, round(zoom - 0.1)))}>-</button>
							<span>{Math.round(zoom * 100)}%</span>
							<button type="button" class="rounded px-2 py-1 hover:bg-slate-100" aria-label="Perbesar" onclick={() => (zoom = Math.min(1.6, round(zoom + 0.1)))}>+</button>
							<Button size="sm" variant="ghost" onclick={resetSide}>Reset contoh</Button>
						</div>
					</div>
					<div class="overflow-auto rounded-xl border border-slate-200 bg-[#ecebe4] p-4" bind:clientWidth={canvasWidth}>
						<div class="mx-auto" style:width="{size.width * MM * scale}px" style:height="{size.height * MM * scale}px">
							<div class="origin-top-left rounded-[3mm] shadow-lg" style:transform="scale({scale})" style:width="{size.width}mm">
								<CardFace
									{side}
									width={size.width}
									height={size.height}
									{institution}
									{logo}
									editable
									{showGrid}
									{guideX}
									{guideY}
									selected={selectedId}
									onPick={pick}
									onKey={onCanvasKey}
									onSelect={(id) => (selectedId = id)}
								/>
							</div>
						</div>
					</div>
					<p class="text-xs text-slate-600">{size.width} × {size.height} mm · Seret elemen untuk memindahkan, tarik sudut kanan bawah untuk mengubah ukuran, gunakan tombol panah untuk geser presisi.</p>
				{/if}
			</main>

			<!-- RIGHT PANE: Inspector -->
			<aside class="min-w-0 space-y-3 {mobilePane === 'props' ? '' : 'hidden'} xl:block">
				{#if templateId}
					<fieldset class="space-y-2.5 rounded-xl border border-slate-200 bg-white p-3" disabled={!canWrite}>
						<legend class="sr-only">Properti templat kartu</legend>
						<h2 class="text-sm font-semibold text-slate-900">Templat kartu</h2>
						<label class={fieldLabelClass}><span class="text-xs text-slate-600">Nama templat</span><input class={controlClass} bind:value={name} /></label>
						<div class="grid grid-cols-2 gap-2">
							<label class={fieldLabelClass}>
								<span class="text-xs text-slate-600">Kategori</span>
								<select class={controlClass} bind:value={category}>
									{#each CARD_CATEGORIES as [k, lbl] (k)}<option value={k}>{lbl}</option>{/each}
								</select>
							</label>
							<label class={fieldLabelClass}>
								<span class="text-xs text-slate-600">Akses peran</span>
								<input class={controlClass} bind:value={accessRole} placeholder="Semua" />
							</label>
						</div>
						<div class="grid grid-cols-2 gap-2">
							<label class={fieldLabelClass}>
								<span class="text-xs text-slate-600">Ukuran</span>
								<select class={controlClass} bind:value={sizeCode}>
									{#each Object.entries(CARD_SIZES) as [k, info] (k)}<option value={k}>{info.label}</option>{/each}
								</select>
							</label>
							<label class={fieldLabelClass}>
								<span class="text-xs text-slate-600">Orientasi</span>
								<select class={controlClass} value={orientation} onchange={(e) => (front = { ...front, orientation: e.currentTarget.value as "landscape" | "portrait" })}>
									<option value="landscape">Mendatar</option>
									<option value="portrait">Tegak</option>
								</select>
							</label>
						</div>
						{#if sizeCode === "CUSTOM"}
							<div class="grid grid-cols-2 gap-2">
								<label class={fieldLabelClass}><span class="text-xs text-slate-600">Lebar (mm)</span><input class={controlClass} type="number" min="30" max="300" bind:value={customWidthMm} /></label>
								<label class={fieldLabelClass}><span class="text-xs text-slate-600">Tinggi (mm)</span><input class={controlClass} type="number" min="30" max="300" bind:value={customHeightMm} /></label>
							</div>
						{/if}
						<div class="grid grid-cols-2 gap-2">
							<label class={fieldLabelClass}>
								<span class="text-xs text-slate-600">Warna latar</span>
								<input class="h-10 w-full cursor-pointer rounded border border-slate-300 bg-white" type="color" value={side.background ?? "#ffffff"} oninput={(e) => updateSide({ ...side, background: e.currentTarget.value })} />
							</label>
							<div class="flex flex-col justify-end">
								{#if side.bg_image}
									<button type="button" class="min-h-10 rounded border border-red-200 px-2 text-xs text-red-700 hover:bg-red-50" onclick={() => updateSide({ ...side, bg_image: undefined })}>Hapus latar</button>
								{:else}
									<label class="flex min-h-10 cursor-pointer items-center justify-center rounded border border-dashed border-slate-300 text-[11px] hover:bg-slate-50">
										Latar gambar
										<input type="file" accept="image/png,image/jpeg,image/webp,image/svg+xml" class="sr-only" onchange={(e) => uploadAsset(e, "BACKGROUND", (url) => updateSide({ ...side, bg_image: url }))} />
									</label>
								{/if}
							</div>
						</div>
						<label class="flex items-center gap-2 text-xs"><input type="checkbox" class="accent-teal-800" bind:checked={isDefault} /> Jadikan default</label>
						<label class="flex items-center gap-2 text-xs"><input type="checkbox" class="accent-teal-800" bind:checked={isFavorite} /> Tandai favorit</label>
						<label class="flex items-center gap-2 text-xs"><input type="checkbox" class="accent-teal-800" bind:checked={showPhotoOnVerify} /> Tampilkan foto saat scan QR</label>
					</fieldset>

					{#if selected}
						<fieldset class="space-y-2.5 rounded-xl border border-slate-200 bg-white p-3" disabled={!canWrite}>
							<legend class="sr-only">Elemen terpilih</legend>
							<div class="flex items-center justify-between gap-1">
								<h2 class="text-sm font-semibold text-slate-900">{ELEMENT_LABELS[selected.type]}</h2>
								<div class="flex gap-0.5">
									<button type="button" class="rounded p-1 hover:bg-slate-100" title="Ke paling depan" onclick={() => reorder("front")}>⤒</button>
									<button type="button" class="rounded p-1 hover:bg-slate-100" title="Naik 1 layer" onclick={() => reorder("up")}>↑</button>
									<button type="button" class="rounded p-1 hover:bg-slate-100" title="Turun 1 layer" onclick={() => reorder("down")}>↓</button>
									<button type="button" class="rounded p-1 hover:bg-slate-100" title="Ke paling belakang" onclick={() => reorder("back")}>⤓</button>
									<button type="button" class="rounded p-1 hover:bg-slate-100" title="Duplikasi" onclick={duplicateSelected}><Icon name="copy" size={14} /></button>
									<button type="button" class="rounded p-1 text-red-600 hover:bg-red-50" title="Hapus" disabled={selected.locked} onclick={removeSelected}><Icon name="x" size={14} /></button>
								</div>
							</div>
							<label class="flex items-center gap-2 text-xs"><input type="checkbox" class="accent-teal-800" checked={selected.locked === true} onchange={(e) => updateSelected({ locked: e.currentTarget.checked })} /> Kunci posisi elemen</label>

							<div class="grid grid-cols-2 gap-2">
								{#each [["x", "X (mm)"], ["y", "Y (mm)"], ["w", "Lebar"], ["h", "Tinggi"], ["rotation", "Rotasi (°)"], ["opacity", "Opasitas"]] as [k, lbl] (k)}
									{@const prop = k as "x" | "y" | "w" | "h" | "rotation" | "opacity"}
									<label class={fieldLabelClass}>
										<span class="text-[11px] text-slate-600">{lbl}</span>
										<input class="{controlClass} h-9 text-xs" type="number" step={prop === "opacity" ? "0.1" : prop === "rotation" ? "1" : "0.5"} value={selected[prop] ?? (prop === "opacity" ? 1 : 0)} oninput={(e) => updateSelected({ [prop]: num(e.currentTarget.value, prop === "opacity" ? 1 : 0) })} />
									</label>
								{/each}
							</div>

							{#if selected.type === "text"}
								<label class={fieldLabelClass}><span class="text-xs text-slate-600">Teks</span><textarea class="{controlClass} py-1.5 text-xs" rows="3" value={selected.text ?? ""} oninput={(e) => updateSelected({ text: e.currentTarget.value })}></textarea></label>
							{:else if selected.type === "field"}
								<label class={fieldLabelClass}>
									<span class="text-xs text-slate-600">Variabel anggota</span>
									<select class="{controlClass} h-9 text-xs" value={selected.field} onchange={(e) => updateSelected({ field: e.currentTarget.value as CardField })}>
										{#each Object.entries(CARD_FIELDS) as [k, info] (k)}<option value={k}>{info.label}</option>{/each}
									</select>
								</label>
							{/if}

							{#if selected.type === "text" || selected.type === "field"}
								<div class="grid grid-cols-2 gap-2">
									<label class={fieldLabelClass}><span class="text-xs text-slate-600">Ukuran (pt)</span><input class="{controlClass} h-9 text-xs" type="number" min="4" max="32" step="0.5" value={selected.size_pt ?? 8} oninput={(e) => updateSelected({ size_pt: num(e.currentTarget.value, 8) })} /></label>
									<label class={fieldLabelClass}>
										<span class="text-xs text-slate-600">Rata</span>
										<select class="{controlClass} h-9 text-xs" value={selected.align ?? "left"} onchange={(e) => updateSelected({ align: e.currentTarget.value as CardElement["align"] })}>
											<option value="left">Kiri</option><option value="center">Tengah</option><option value="right">Kanan</option>
										</select>
									</label>
									<label class={fieldLabelClass}><span class="text-xs text-slate-600">Warna</span><input class="h-9 w-full cursor-pointer rounded border bg-white" type="color" value={selected.color ?? "#13241d"} oninput={(e) => updateSelected({ color: e.currentTarget.value })} /></label>
									<div class="flex items-end gap-2 pb-1 text-xs">
										<label class="flex items-center gap-1"><input type="checkbox" checked={selected.bold === true} onchange={(e) => updateSelected({ bold: e.currentTarget.checked })} /> B</label>
										<label class="flex items-center gap-1"><input type="checkbox" checked={selected.italic === true} onchange={(e) => updateSelected({ italic: e.currentTarget.checked })} /> I</label>
									</div>
								</div>
							{:else if selected.type === "qr"}
								<div class="grid grid-cols-2 gap-2">
									<label class={fieldLabelClass}><span class="text-xs text-slate-600">Warna QR</span><input class="h-9 w-full cursor-pointer rounded border" type="color" value={selected.qr_color ?? "#000000"} oninput={(e) => updateSelected({ qr_color: e.currentTarget.value })} /></label>
									<label class={fieldLabelClass}><span class="text-xs text-slate-600">ECC</span>
										<select class="{controlClass} h-9 text-xs" value={selected.qr_ecc ?? "M"} onchange={(e) => updateSelected({ qr_ecc: e.currentTarget.value as CardElement["qr_ecc"] })}>
											<option value="L">L</option><option value="M">M</option><option value="Q">Q</option><option value="H">H</option>
										</select>
									</label>
								</div>
								<label class={fieldLabelClass}><span class="text-xs text-slate-600">Label QR</span><input class="{controlClass} h-9 text-xs" value={selected.qr_label ?? ""} oninput={(e) => updateSelected({ qr_label: e.currentTarget.value })} /></label>
							{:else if selected.type === "barcode"}
								<label class={fieldLabelClass}>
									<span class="text-xs text-slate-600">Sumber data barcode</span>
									<select class="{controlClass} h-9 text-xs" value={selected.barcode_field ?? "number"} onchange={(e) => updateSelected({ barcode_field: e.currentTarget.value as CardElement["barcode_field"] })}>
										<option value="number">Nomor anggota / NIS / NIP</option>
										<option value="card_uid">UID kartu</option>
										<option value="holder_name">Nama pemegang</option>
									</select>
								</label>
								<label class="flex items-center gap-2 text-xs"><input type="checkbox" checked={selected.barcode_show_text !== false} onchange={(e) => updateSelected({ barcode_show_text: e.currentTarget.checked })} /> Tampilkan teks di bawah barcode</label>
							{:else if selected.type === "rect" || selected.type === "circle" || selected.type === "line"}
								<div class="grid grid-cols-2 gap-2">
									<label class={fieldLabelClass}><span class="text-xs text-slate-600">Warna isi</span><input class="h-9 w-full cursor-pointer rounded border" type="color" value={selected.fill ?? "#0b6b4e"} oninput={(e) => updateSelected({ fill: e.currentTarget.value })} /></label>
									{#if selected.type !== "line"}
										<label class={fieldLabelClass}><span class="text-xs text-slate-600">Sudut (mm)</span><input class="{controlClass} h-9 text-xs" type="number" min="0" max="60" value={selected.radius ?? 0} oninput={(e) => updateSelected({ radius: num(e.currentTarget.value, 0) })} /></label>
									{/if}
								</div>
							{:else if selected.type === "signature" || selected.type === "stamp" || selected.type === "image" || selected.type === "logo"}
								<label class="flex min-h-9 cursor-pointer items-center justify-center rounded border border-dashed border-slate-300 text-xs hover:bg-slate-50">
									Unggah gambar elemen
									<input type="file" accept="image/png,image/jpeg,image/webp,image/svg+xml" class="sr-only" onchange={(e) => uploadAsset(e, selected.type === "signature" ? "SIGNATURE" : selected.type === "stamp" ? "STAMP" : "LOGO", (url) => updateSelected({ src: url }))} />
								</label>
							{/if}
						</fieldset>
					{/if}
				{/if}
			</aside>
		</div>
	{/if}
</div>
