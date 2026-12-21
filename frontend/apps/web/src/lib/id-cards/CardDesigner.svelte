<script lang="ts">
// Card designer: lay out both sides of an ID card by dragging elements on a live card,
// with sample data shown in place. Designs are saved to the card template
// (`PATCH /api/v1/id_cards/templates/{id}`) and used by the print sheet.
import { onMount } from "svelte";
import { session } from "#lib";
import { viewHref } from "../app/viewSlugs";
import { loadPrintProfile } from "../print/loadProfile";
import { controlClass, fieldLabelClass, fieldLabelTextClass } from "../shared/ui/form/control";
import { Banner, Button, EmptyState, Icon, PageHeader } from "../shared/ui/index";
import CardFace from "./CardFace.svelte";
import {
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
	front_json: unknown;
	back_json: unknown;
}

const MM = 96 / 25.4;
const canWrite = $derived(
	session.isSuperadmin || session.permissions.length === 0 || session.permissions.includes("HR_WRITE"),
);

let templates = $state<Template[]>([]);
let templateId = $state("");
let name = $state("");
let sizeCode = $state<CardSizeCode>("CR80");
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

const orientation = $derived(front.orientation ?? "landscape");
const size = $derived(cardSize(sizeCode, orientation));
const side = $derived(sideKey === "front" ? front : back);
const selected = $derived(side.elements.find((e) => e.id === selectedId) ?? null);
const scale = $derived(canvasWidth > 0 ? Math.min(5, (canvasWidth - 16) / (size.width * MM)) : 3);
const institution = $derived(session.activeContext?.workspace_name ?? "");
const currentJson = $derived(JSON.stringify({ name, sizeCode, front, back }));
const dirty = $derived(Boolean(templateId) && currentJson !== savedJson);

onMount(async () => {
	try {
		const [profile, res] = await Promise.all([
			loadPrintProfile(),
			session.client.apiList<{ data: Template[] }>("/id_cards/templates", "limit=100"),
		]);
		logo = profile.letterhead.logo ?? null;
		templates = res.data ?? [];
		if (templates[0]) selectTemplate(templates[0].id);
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal memuat templat kartu.";
	} finally {
		loading = false;
	}
});

function selectTemplate(id: string) {
	const tpl = templates.find((t) => t.id === id);
	if (!tpl) return;
	templateId = tpl.id;
	name = tpl.name;
	sizeCode = (tpl.size_code in CARD_SIZES ? tpl.size_code : "CR80") as CardSizeCode;
	front = normalizeSide(tpl.front_json, defaultFront());
	back = normalizeSide(tpl.back_json, defaultBack());
	selectedId = null;
	savedJson = JSON.stringify({ name, sizeCode, front, back });
}

async function createTemplate() {
	const title = newName.trim();
	if (!title) {
		error = "Isi nama desain baru terlebih dahulu.";
		return;
	}
	error = null;
	try {
		const res = await session.client.apiWrite<{ id: string }>("/id_cards/templates", {
			method: "POST",
			body: JSON.stringify({ name: title, front_json: defaultFront(), back_json: defaultBack() }),
		});
		const tpl: Template = { id: res.data.id, name: title, size_code: "CR80", front_json: defaultFront(), back_json: defaultBack() };
		templates = [...templates, tpl].sort((a, b) => a.name.localeCompare(b.name));
		newName = "";
		selectTemplate(tpl.id);
		notice = `Desain "${title}" dibuat dari contoh bawaan. Geser elemen, lalu simpan.`;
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
		await session.client.apiWrite(`/id_cards/templates/${encodeURIComponent(templateId)}`, {
			method: "PATCH",
			body: JSON.stringify({ name: name.trim(), size_code: sizeCode, front_json: front, back_json: back }),
		});
		savedJson = currentJson;
		templates = templates.map((t) =>
			t.id === templateId ? { ...t, name: name.trim(), size_code: sizeCode, front_json: front, back_json: back } : t,
		);
		notice = "Desain kartu tersimpan. Cetak kartu dari menu Cetak massal.";
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal menyimpan desain.";
	} finally {
		saving = false;
	}
}

function updateSide(next: CardSide) {
	if (sideKey === "front") front = next;
	else back = next;
}

function updateSelected(patch: Partial<CardElement>) {
	if (!selected) return;
	updateSide({
		...side,
		elements: side.elements.map((e) => (e.id === selected.id ? { ...e, ...patch } : e)),
	});
}

function addElement(type: ElementType) {
	const base: CardElement = {
		id: newElementId(),
		type,
		x: 5,
		y: 5,
		w: type === "qr" ? 16 : type === "photo" ? 18 : type === "logo" ? 10 : type === "rect" ? 30 : 40,
		h: type === "qr" ? 16 : type === "photo" ? 24 : type === "logo" ? 10 : type === "rect" ? 6 : 5,
		size_pt: 8,
		color: "#13241d",
		align: "left",
	};
	if (type === "text") base.text = "Teks baru";
	if (type === "field") base.field = "holder_name";
	if (type === "rect") base.fill = "#0b6b4e";
	updateSide({ ...side, elements: [...side.elements, base] });
	selectedId = base.id;
}

function removeSelected() {
	if (!selected) return;
	updateSide({ ...side, elements: side.elements.filter((e) => e.id !== selected.id) });
	selectedId = null;
}

function reorder(delta: number) {
	if (!selected) return;
	const list = [...side.elements];
	const at = list.findIndex((e) => e.id === selected.id);
	const to = Math.min(list.length - 1, Math.max(0, at + delta));
	list.splice(to, 0, ...list.splice(at, 1));
	updateSide({ ...side, elements: list });
}

function resetSide() {
	if (!confirm("Ganti sisi ini dengan desain contoh?")) return;
	updateSide(sideKey === "front" ? { ...defaultFront(), orientation } : defaultBack());
	selectedId = null;
}

const round = (n: number) => Math.round(n * 10) / 10;

function pick(id: string, event: PointerEvent) {
	selectedId = id;
	if (!canWrite) return;
	const el = side.elements.find((e) => e.id === id);
	if (!el) return;
	const startX = event.clientX;
	const startY = event.clientY;
	const origin = { x: el.x, y: el.y, w: el.w, h: el.h };
	const target = event.currentTarget as HTMLElement;
	const rect = target.getBoundingClientRect();
	// Dragging near the bottom-right corner resizes instead of moving.
	const resizing = event.clientX > rect.right - 14 && event.clientY > rect.bottom - 14;
	target.setPointerCapture(event.pointerId);
	const move = (e: PointerEvent) => {
		const dx = (e.clientX - startX) / (scale * MM);
		const dy = (e.clientY - startY) / (scale * MM);
		if (resizing) {
			updateSelected({ w: round(Math.max(2, origin.w + dx)), h: round(Math.max(2, origin.h + dy)) });
		} else {
			updateSelected({
				x: round(Math.min(size.width - 1, Math.max(-origin.w + 1, origin.x + dx))),
				y: round(Math.min(size.height - 1, Math.max(-origin.h + 1, origin.y + dy))),
			});
		}
	};
	const up = () => {
		target.removeEventListener("pointermove", move);
		target.removeEventListener("pointerup", up);
		target.removeEventListener("pointercancel", up);
	};
	target.addEventListener("pointermove", move);
	target.addEventListener("pointerup", up);
	target.addEventListener("pointercancel", up);
}

function onCanvasKey(event: KeyboardEvent) {
	if (!selected || !canWrite) return;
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
		updateSelected({ x: round(selected.x + delta[0]), y: round(selected.y + delta[1]) });
	} else if (event.key === "Delete" || event.key === "Backspace") {
		event.preventDefault();
		removeSelected();
	}
}

function num(value: string, fallback: number): number {
	const n = Number(value.replace(",", "."));
	return Number.isFinite(n) ? n : fallback;
}

function setOrientation(value: "landscape" | "portrait") {
	front = { ...front, orientation: value };
}
</script>

<div class="space-y-4">
	<PageHeader
		title="Desainer kartu"
		description="Atur tata letak kartu identitas depan dan belakang. Geser elemen langsung di kartu; sudut kanan bawah elemen untuk mengubah ukuran. Data contoh diganti data pemegang saat dicetak."
		icon="layout"
		crumbs={[
			{ label: "Admin", href: "/" },
			{ label: "Kartu Identitas", href: `/modules/${code}` },
			{ label: "Desainer kartu" },
		]}
	>
		{#snippet actions()}
			<Button href={viewHref(code, "cetak-massal")} icon="printer">Cetak massal</Button>
			{#if canWrite}
				<Button variant="primary" icon="check" onclick={save} loading={saving} disabled={!dirty}>Simpan desain</Button>
			{/if}
		{/snippet}
	</PageHeader>

	{#if notice}<Banner tone="success" onDismiss={() => (notice = null)}>{notice}</Banner>{/if}
	{#if error}<Banner tone="danger" onDismiss={() => (error = null)}>{error}</Banner>{/if}
	{#if !canWrite}
		<Banner tone="info">Peran Anda hanya dapat melihat desain. Mengubah desain memerlukan izin tulis kepegawaian.</Banner>
	{/if}

	<section class="flex flex-wrap items-end gap-3 rounded-xl border border-slate-200 bg-white p-4">
		<label class="{fieldLabelClass} min-w-48 flex-1">
			<span class={fieldLabelTextClass}>Desain</span>
			<select class={controlClass} value={templateId} onchange={(e) => selectTemplate(e.currentTarget.value)} disabled={loading || !templates.length}>
				{#if !templates.length}<option value="">Belum ada desain</option>{/if}
				{#each templates as tpl (tpl.id)}
					<option value={tpl.id}>{tpl.name}</option>
				{/each}
			</select>
		</label>
		{#if canWrite}
			<label class="{fieldLabelClass} min-w-48 flex-1">
				<span class={fieldLabelTextClass}>Nama desain baru</span>
				<input class={controlClass} maxlength="120" placeholder="mis. Kartu siswa 2026" bind:value={newName} />
			</label>
			<Button icon="plus" onclick={createTemplate}>Buat desain</Button>
		{/if}
	</section>

	{#if loading}
		<p class="text-sm text-slate-600">Memuat desain…</p>
	{:else if !templateId}
		<EmptyState icon="layout" title="Belum ada desain kartu" description="Buat desain pertama dengan nama di atas. Desain contoh berisi logo, nama lembaga, foto, data pemegang, dan kode QR." />
	{:else}
		<div class="grid gap-5 xl:grid-cols-[minmax(0,1fr)_22rem]">
			<div class="min-w-0 space-y-3">
				<div class="flex flex-wrap items-center gap-2">
					<div class="flex gap-1 rounded-lg border border-slate-200 bg-white p-1" role="tablist" aria-label="Sisi kartu">
						{#each [["front", "Depan"], ["back", "Belakang"]] as [key, text] (key)}
							<button type="button" role="tab" aria-selected={sideKey === key} class="min-h-10 rounded-md px-4 text-sm font-medium {sideKey === key ? 'bg-teal-700 text-white' : 'text-slate-700 hover:bg-slate-100'}" onclick={() => { sideKey = key as "front" | "back"; selectedId = null; }}>{text}</button>
						{/each}
					</div>
					<span class="text-xs text-slate-600">{size.width} × {size.height} mm · panah untuk menggeser 0,5 mm (Shift: 2 mm)</span>
				</div>
				<div
					class="overflow-hidden rounded-xl border border-slate-200 bg-slate-100 p-2"
					bind:clientWidth={canvasWidth}
				>
					<div class="mx-auto" style:width="{size.width * MM * scale}px" style:height="{size.height * MM * scale}px">
						<div class="origin-top-left rounded-[3mm] shadow-lg" style:transform="scale({scale})" style:width="{size.width}mm">
							<CardFace {side} width={size.width} height={size.height} {institution} {logo} editable selected={selectedId} onPick={pick} onKey={onCanvasKey} onSelect={(id) => (selectedId = id)} />
						</div>
					</div>
				</div>
				{#if canWrite}
					<div class="flex flex-wrap gap-2">
						{#each Object.entries(ELEMENT_LABELS) as [type, text] (type)}
							<Button size="sm" icon="plus" onclick={() => addElement(type as ElementType)}>{text}</Button>
						{/each}
						<Button size="sm" variant="ghost" icon="rotate" onclick={resetSide}>Pakai contoh</Button>
					</div>
				{/if}
			</div>

			<aside class="min-w-0 space-y-4">
				<fieldset class="space-y-3 rounded-xl border border-slate-200 bg-white p-4" disabled={!canWrite}>
					<legend class="sr-only">Pengaturan kartu</legend>
					<h2 class="text-base font-semibold text-slate-900">Kartu</h2>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Nama desain</span>
						<input class={controlClass} maxlength="120" bind:value={name} />
					</label>
					<div class="grid grid-cols-2 gap-3">
						<label class={fieldLabelClass}>
							<span class={fieldLabelTextClass}>Ukuran</span>
							<select class={controlClass} bind:value={sizeCode}>
								{#each Object.entries(CARD_SIZES) as [codeKey, info] (codeKey)}
									<option value={codeKey}>{info.label}</option>
								{/each}
							</select>
						</label>
						<label class={fieldLabelClass}>
							<span class={fieldLabelTextClass}>Arah</span>
							<select class={controlClass} value={orientation} onchange={(e) => setOrientation(e.currentTarget.value as "landscape" | "portrait")}>
								<option value="landscape">Mendatar</option>
								<option value="portrait">Tegak</option>
							</select>
						</label>
					</div>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Warna latar sisi ini</span>
						<input class="h-11 w-full cursor-pointer rounded-md border border-slate-300 bg-white" type="color" value={side.background ?? "#ffffff"} oninput={(e) => updateSide({ ...side, background: e.currentTarget.value })} />
					</label>
					{#if !logo}
						<p class="text-xs text-slate-600">Logo kartu diambil dari logo kop. Unggah di <a class="font-medium text-teal-800 underline" href="/print-settings">Kop &amp; cetak</a>.</p>
					{/if}
				</fieldset>

				<fieldset class="space-y-3 rounded-xl border border-slate-200 bg-white p-4" disabled={!canWrite}>
					<legend class="sr-only">Elemen terpilih</legend>
					{#if selected}
						<div class="flex items-center justify-between gap-2">
							<h2 class="text-base font-semibold text-slate-900">{ELEMENT_LABELS[selected.type]}</h2>
							<span class="flex gap-1">
								<button type="button" class="grid size-10 place-items-center rounded-md text-slate-700 hover:bg-slate-100" aria-label="Pindah ke depan" title="Pindah ke depan" onclick={() => reorder(1)}><Icon name="chevron-up" size={16} /></button>
								<button type="button" class="grid size-10 place-items-center rounded-md text-slate-700 hover:bg-slate-100" aria-label="Pindah ke belakang" title="Pindah ke belakang" onclick={() => reorder(-1)}><Icon name="chevron-down" size={16} /></button>
								<button type="button" class="grid size-10 place-items-center rounded-md text-red-700 hover:bg-red-50" aria-label="Hapus elemen" title="Hapus elemen" onclick={removeSelected}><Icon name="x" size={16} /></button>
							</span>
						</div>
						{#if selected.type === "text"}
							<label class={fieldLabelClass}>
								<span class={fieldLabelTextClass}>Teks</span>
								<textarea class="{controlClass} py-2" rows="3" maxlength="200" value={selected.text ?? ""} oninput={(e) => updateSelected({ text: e.currentTarget.value })}></textarea>
							</label>
						{:else if selected.type === "field"}
							<label class={fieldLabelClass}>
								<span class={fieldLabelTextClass}>Data</span>
								<select class={controlClass} value={selected.field} onchange={(e) => updateSelected({ field: e.currentTarget.value as CardField })}>
									{#each Object.entries(CARD_FIELDS) as [key, info] (key)}
										<option value={key}>{info.label}</option>
									{/each}
								</select>
							</label>
						{/if}
						<div class="grid grid-cols-2 gap-3">
							{#each [["x", "Kiri (mm)"], ["y", "Atas (mm)"], ["w", "Lebar (mm)"], ["h", "Tinggi (mm)"]] as [key, text] (key)}
								{@const prop = key as "x" | "y" | "w" | "h"}
								<label class={fieldLabelClass}>
									<span class="mb-1 block text-xs text-slate-600">{text}</span>
									<input class={controlClass} type="number" step="0.5" value={selected[prop]} oninput={(e) => updateSelected({ [prop]: num(e.currentTarget.value, selected[prop]) })} />
								</label>
							{/each}
						</div>
						{#if selected.type === "text" || selected.type === "field"}
							<div class="grid grid-cols-2 gap-3">
								<label class={fieldLabelClass}>
									<span class="mb-1 block text-xs text-slate-600">Ukuran huruf (pt)</span>
									<input class={controlClass} type="number" min="4" max="28" step="0.5" value={selected.size_pt ?? 8} oninput={(e) => updateSelected({ size_pt: num(e.currentTarget.value, 8) })} />
								</label>
								<label class={fieldLabelClass}>
									<span class="mb-1 block text-xs text-slate-600">Perataan</span>
									<select class={controlClass} value={selected.align ?? "left"} onchange={(e) => updateSelected({ align: e.currentTarget.value as "left" | "center" | "right" })}>
										<option value="left">Kiri</option>
										<option value="center">Tengah</option>
										<option value="right">Kanan</option>
									</select>
								</label>
								<label class={fieldLabelClass}>
									<span class="mb-1 block text-xs text-slate-600">Warna teks</span>
									<input class="h-11 w-full cursor-pointer rounded-md border border-slate-300 bg-white" type="color" value={selected.color ?? "#13241d"} oninput={(e) => updateSelected({ color: e.currentTarget.value })} />
								</label>
								<label class="flex min-h-11 items-end gap-2 pb-2 text-sm text-slate-800">
									<input type="checkbox" class="size-4 accent-teal-700" checked={selected.bold === true} onchange={(e) => updateSelected({ bold: e.currentTarget.checked })} />
									Tebal
								</label>
							</div>
						{/if}
						{#if selected.type === "rect"}
							<label class={fieldLabelClass}>
								<span class="mb-1 block text-xs text-slate-600">Warna bidang</span>
								<input class="h-11 w-full cursor-pointer rounded-md border border-slate-300 bg-white" type="color" value={selected.fill ?? "#0b6b4e"} oninput={(e) => updateSelected({ fill: e.currentTarget.value })} />
							</label>
						{/if}
						{#if selected.type === "rect" || selected.type === "photo"}
							<label class={fieldLabelClass}>
								<span class="mb-1 block text-xs text-slate-600">Sudut membulat (mm)</span>
								<input class={controlClass} type="number" min="0" max="20" step="0.5" value={selected.radius ?? 0} oninput={(e) => updateSelected({ radius: num(e.currentTarget.value, 0) })} />
							</label>
						{/if}
					{:else}
						<h2 class="text-base font-semibold text-slate-900">Elemen</h2>
						<p class="text-sm text-slate-600">Pilih elemen di kartu untuk mengubah posisi, ukuran, teks, dan warnanya, atau tambahkan elemen baru dengan tombol di bawah kartu.</p>
					{/if}
				</fieldset>
			</aside>
		</div>
	{/if}
</div>
