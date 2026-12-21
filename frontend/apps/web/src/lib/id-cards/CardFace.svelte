<script lang="ts">
// One side of an ID card, drawn in millimetres. In the designer every element is a
// button that can be selected and dragged; in previews and print it is plain markup.
import {
	type CardData,
	type CardElement,
	type CardSide,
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
	onPick?: (id: string, event: PointerEvent) => void;
	onKey?: (event: KeyboardEvent) => void;
	onSelect?: (id: string) => void;
} = $props();

const qr = $derived(qrPath(qrPayload || data?.qr_payload || "EDUTREN:CONTOH"));

function boxStyle(el: CardElement): string {
	const parts = [
		`left:${el.x}mm`,
		`top:${el.y}mm`,
		`width:${el.w}mm`,
		`height:${el.h}mm`,
	];
	if (el.type === "rect" && el.fill) parts.push(`background:${el.fill}`);
	if (el.radius) parts.push(`border-radius:${el.radius}mm`);
	if (el.type === "text" || el.type === "field") {
		parts.push(`font-size:${el.size_pt ?? 8}pt`, `text-align:${el.align ?? "left"}`);
		if (el.bold) parts.push("font-weight:700");
		if (el.color) parts.push(`color:${el.color}`);
	}
	return parts.join(";");
}

function label(el: CardElement): string {
	if (el.type === "text") return el.text || ELEMENT_LABELS.text;
	if (el.type === "field") return fieldValue(el.field, data, institution) || ELEMENT_LABELS.field;
	return ELEMENT_LABELS[el.type];
}
</script>

{#snippet content(el: CardElement)}
	{#if el.type === "text"}
		<span class="txt">{el.text ?? ""}</span>
	{:else if el.type === "field"}
		<span class="txt">{fieldValue(el.field, data, institution)}</span>
	{:else if el.type === "qr"}
		<svg viewBox="0 0 {qr.size} {qr.size}" class="fill" shape-rendering="crispEdges" aria-hidden="true">
			<rect width={qr.size} height={qr.size} fill="#fff" />
			<path d={qr.path} fill="#000" />
		</svg>
	{:else if el.type === "logo"}
		{#if logo}
			<img src={logo} alt="" class="fill contain" />
		{:else}
			<span class="ph">Logo</span>
		{/if}
	{:else if el.type === "photo"}
		<span class="ph photo">Foto<br />3 × 4</span>
	{/if}
{/snippet}

<div class="card" style="width:{width}mm;height:{height}mm;background:{side.background ?? '#ffffff'}">
	{#each side.elements as el (el.id)}
		{#if editable}
			<button
				type="button"
				class="el edit"
				class:sel={selected === el.id}
				style={boxStyle(el)}
				aria-label="{ELEMENT_LABELS[el.type]}: {label(el)}"
				aria-pressed={selected === el.id}
				onpointerdown={(event) => onPick?.(el.id, event)}
				onfocus={() => onSelect?.(el.id)}
				onkeydown={onKey}
			>
				{@render content(el)}
			</button>
		{:else}
			<div class="el" style={boxStyle(el)}>{@render content(el)}</div>
		{/if}
	{/each}
</div>

<style>
	.card {
		position: relative;
		overflow: hidden;
		box-sizing: border-box;
		color: #13241d;
		font-family: "Plus Jakarta Sans Variable", Arimo, Arial, sans-serif;
		line-height: 1.2;
		color-scheme: light;
		print-color-adjust: exact;
		-webkit-print-color-adjust: exact;
	}
	.el {
		position: absolute;
		box-sizing: border-box;
		overflow: hidden;
		margin: 0;
		padding: 0;
		border: 0;
		background: transparent;
		font: inherit;
		color: inherit;
		text-align: inherit;
	}
	.edit {
		cursor: move;
		touch-action: none;
		outline: 0.15mm dashed transparent;
	}
	.edit:hover {
		outline-color: rgba(11, 107, 78, 0.6);
	}
	.edit.sel {
		outline: 0.3mm solid #c9a227;
		z-index: 2;
	}
	.txt {
		display: block;
		white-space: pre-line;
		overflow-wrap: anywhere;
	}
	.fill {
		display: block;
		width: 100%;
		height: 100%;
	}
	.contain {
		object-fit: contain;
	}
	.ph {
		display: grid;
		place-items: center;
		width: 100%;
		height: 100%;
		border: 0.25mm dashed #9aa7a0;
		color: #6b7a72;
		font-size: 6pt;
		text-align: center;
	}
	.photo {
		background: #f1f4f2;
	}
</style>
