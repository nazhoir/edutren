<script lang="ts">
// One side of an ID card drawn in millimetres. Supports all 12 element types,
// rotation, opacity, lock indicator, Code 128 barcode, real member photos,
// custom QR ECC/color/label, background image, snap grid, and alignment guides.
// The designer, the preview, and paper all draw this one markup, so they look the same; the
// designer only lays transparent buttons over it.
import { code128Path } from "./barcode";
import {
	type CardData,
	type CardElement,
	type CardSide,
	barcodeValue,
	ELEMENT_LABELS,
	fieldValue,
	qrPath,
} from "./design";

const {
	side,
	width,
	height,
	data = null,
	institution = "",
	logo = null,
	qrPayload = "",
	editable = false,
	selected = null,
	showGrid = false,
	guideX = null,
	guideY = null,
	onPick,
	onKey,
	onSelect,
}: {
	side: CardSide;
	width: number;
	height: number;
	data?: CardData | null;
	institution?: string;
	logo?: string | null;
	qrPayload?: string;
	editable?: boolean;
	selected?: string | null;
	showGrid?: boolean;
	guideX?: number | null;
	guideY?: number | null;
	onPick?: (id: string, event: PointerEvent) => void;
	onKey?: (event: KeyboardEvent) => void;
	onSelect?: (id: string) => void;
} = $props();

const resolvedQrPayload = $derived(
	qrPayload || data?.verify_url || data?.qr_payload || "https://verifikasi.edutren.id/contoh",
);

function placeStyle(el: CardElement): string {
	const parts = [`left:${el.x}mm`, `top:${el.y}mm`, `width:${el.w}mm`, `height:${el.h}mm`];
	if (el.rotation) parts.push(`transform:rotate(${el.rotation}deg)`);
	return parts.join(";");
}

function boxStyle(el: CardElement): string {
	const parts = [placeStyle(el)];
	if (el.opacity !== undefined && el.opacity < 1) parts.push(`opacity:${el.opacity}`);
	if (el.type === "rect" && el.fill) parts.push(`background:${el.fill}`);
	if (el.type === "circle") {
		if (el.fill) parts.push(`background:${el.fill}`);
		parts.push("border-radius:9999px");
	}
	if ((el.type === "rect" || el.type === "circle") && el.stroke && el.stroke_width) {
		parts.push(`border:${el.stroke_width}mm solid ${el.stroke}`);
	}
	if (el.type === "line") {
		parts.push(`background:${el.fill || el.color || "#000000"}`);
	}
	if (el.radius && el.type !== "circle") parts.push(`border-radius:${el.radius}mm`);
	if (el.type === "text" || el.type === "field") {
		parts.push(`font-size:${el.size_pt ?? 8}pt`, `text-align:${el.align ?? "left"}`);
		if (el.font_family) parts.push(`font-family:${el.font_family}`);
		if (el.bold) parts.push("font-weight:700");
		if (el.italic) parts.push("font-style:italic");
		if (el.color) parts.push(`color:${el.color}`);
	}
	return parts.join(";");
}

function label(el: CardElement): string {
	if (el.type === "text") return el.text || ELEMENT_LABELS.text;
	if (el.type === "field")
		return fieldValue(el.field, data, institution) || ELEMENT_LABELS.field;
	return ELEMENT_LABELS[el.type];
}

</script>

{#snippet content(el: CardElement)}
	{#if el.type === "text"}
		<span class="txt">{el.text ?? ""}</span>
	{:else if el.type === "field"}
		<span class="txt">{fieldValue(el.field, data, institution)}</span>
	{:else if el.type === "qr"}
		{@const q = qrPath(resolvedQrPayload, el.qr_ecc ?? "M")}
		<div class="qr-cell" style:background={el.qr_bg ?? "#ffffff"}>
			<svg viewBox="0 0 {q.size} {q.size}" class="fill" shape-rendering="crispEdges" aria-hidden="true">
				<rect width={q.size} height={q.size} fill={el.qr_bg ?? "#ffffff"} />
				<path d={q.path} fill={el.qr_color ?? "#000000"} />
			</svg>
			{#if el.qr_label}
				<span class="qr-cap">{el.qr_label}</span>
			{/if}
		</div>
	{:else if el.type === "barcode"}
		{@const value = barcodeValue(el, data)}
		{#if value}
			{@const bc = code128Path(value)}
			<div class="bc-cell">
				<svg viewBox="0 0 {bc.width} 36" preserveAspectRatio="none" class="bc-svg" shape-rendering="crispEdges" aria-hidden="true">
					<rect width={bc.width} height="36" fill="#ffffff" />
					<path d={bc.path} fill={el.color ?? "#000000"} />
				</svg>
				{#if el.barcode_show_text !== false}
					<span class="bc-txt" style:color={el.color ?? "#000000"}>{bc.text}</span>
				{/if}
			</div>
		{/if}
	{:else if el.type === "logo"}
		{#if el.src || logo}
			<img src={el.src || logo} alt="" class="fill contain" />
		{:else if !data}
			<span class="ph">Logo</span>
		{/if}
	{:else if el.type === "photo"}
		{#if data?.photo_url}
			<img src={data.photo_url} alt={data.holder_name} class="fill cover" style:border-radius="{el.radius ?? 0}mm" />
		{:else}
			<span class="ph photo" style:border-radius="{el.radius ?? 0}mm">Foto<br />3 × 4</span>
		{/if}
	{:else if el.type === "signature" || el.type === "stamp" || el.type === "image"}
		{#if el.src}
			<img src={el.src} alt="" class="fill contain" />
		{:else if !data}
			<span class="ph">{ELEMENT_LABELS[el.type]}</span>
		{/if}
	{/if}
{/snippet}

<div
	class="card"
	style="width:{width}mm;height:{height}mm;background:{side.background ?? '#ffffff'}"
>
	{#if side.bg_image}
		<img src={side.bg_image} alt="" class="bg-img" />
	{/if}
	{#if editable && showGrid}
		<div class="grid-overlay" aria-hidden="true"></div>
	{/if}
	{#if editable && guideX !== null}
		<div class="guide-v" style:left="{guideX}mm" aria-hidden="true"></div>
	{/if}
	{#if editable && guideY !== null}
		<div class="guide-h" style:top="{guideY}mm" aria-hidden="true"></div>
	{/if}

	{#each side.elements as el (el.id)}
		<div class="el" class:words={el.type === "text" || el.type === "field"} style={boxStyle(el)}>{@render content(el)}</div>
	{/each}
	{#if editable}
		{#each side.elements as el (el.id)}
			<button
				type="button"
				class="hit"
				class:sel={selected === el.id}
				class:locked={el.locked}
				style={placeStyle(el)}
				aria-label="{ELEMENT_LABELS[el.type]}: {label(el)}{el.locked ? ' (terkunci)' : ''}"
				aria-pressed={selected === el.id}
				onpointerdown={(event) => onPick?.(el.id, event)}
				onfocus={() => onSelect?.(el.id)}
				onkeydown={onKey}
			></button>
		{/each}
	{/if}
</div>

<style>
	.card {
		position: relative;
		overflow: hidden;
		box-sizing: border-box;
		color: #13241d;
		/* Everything a page around the card could hand down is set here. */
		font: 400 8pt / 1.2 "Plus Jakarta Sans Variable", Arimo, Arial, sans-serif;
		letter-spacing: normal;
		word-spacing: normal;
		text-align: left;
		text-transform: none;
		text-indent: 0;
		-webkit-text-size-adjust: 100%;
		text-size-adjust: 100%;
		/* Letters keep their exact width at every zoom, so lines break the same on paper. */
		text-rendering: geometricPrecision;
		color-scheme: light;
		print-color-adjust: exact;
		-webkit-print-color-adjust: exact;
	}
	.bg-img {
		position: absolute;
		inset: 0;
		width: 100%;
		height: 100%;
		object-fit: cover;
		pointer-events: none;
	}
	.grid-overlay {
		position: absolute;
		inset: 0;
		pointer-events: none;
		background-image:
			linear-gradient(to right, rgba(11, 107, 78, 0.14) 0.15mm, transparent 0.15mm),
			linear-gradient(to bottom, rgba(11, 107, 78, 0.14) 0.15mm, transparent 0.15mm);
		background-size: 2mm 2mm;
	}
	.guide-v {
		position: absolute;
		top: 0;
		bottom: 0;
		width: 0.2mm;
		background: #e9a23b;
		pointer-events: none;
		z-index: 10;
	}
	.guide-h {
		position: absolute;
		left: 0;
		right: 0;
		height: 0.2mm;
		background: #e9a23b;
		pointer-events: none;
		z-index: 10;
	}
	.el {
		position: absolute;
		box-sizing: border-box;
		overflow: hidden;
	}
	/* Text sits in the middle of its box, from the top when it does not fit. */
	.words {
		display: flex;
		flex-direction: column;
		justify-content: safe center;
	}
	.hit {
		position: absolute;
		box-sizing: border-box;
		margin: 0;
		padding: 0;
		border: 0;
		background: transparent;
		cursor: move;
		touch-action: none;
		outline: 0.15mm dashed transparent;
	}
	.hit.locked {
		cursor: not-allowed;
	}
	.hit:hover {
		outline-color: rgba(11, 107, 78, 0.6);
	}
	.hit.sel {
		outline: 0.35mm solid #e9a23b;
		z-index: 5;
	}
	.txt {
		display: block;
		flex: none;
		white-space: pre-line;
		overflow-wrap: anywhere;
	}
	.fill {
		display: block;
		max-width: none;
		width: 100%;
		height: 100%;
	}
	.contain {
		object-fit: contain;
	}
	.cover {
		object-fit: cover;
	}
	.qr-cell {
		display: flex;
		flex-direction: column;
		width: 100%;
		height: 100%;
		padding: 0.4mm;
		box-sizing: border-box;
	}
	.qr-cap {
		font-size: 3.5pt;
		text-align: center;
		color: #13241d;
		line-height: 1;
		margin-top: 0.3mm;
		white-space: nowrap;
		overflow: hidden;
	}
	.bc-cell {
		display: flex;
		flex-direction: column;
		width: 100%;
		height: 100%;
		background: #fff;
		padding: 0.4mm;
		box-sizing: border-box;
	}
	.bc-svg {
		flex: 1;
		width: 100%;
		min-height: 2mm;
	}
	.bc-txt {
		font-family: ui-monospace, SFMono-Regular, monospace;
		font-size: 4pt;
		line-height: 1.1;
		text-align: center;
		white-space: nowrap;
		overflow: hidden;
	}
	.ph {
		display: grid;
		place-items: center;
		width: 100%;
		height: 100%;
		border: 0.25mm dashed #9aa7a0;
		color: #6b7a72;
		font-size: 5.5pt;
		text-align: center;
	}
	.photo {
		background: #f1f4f2;
	}
</style>
