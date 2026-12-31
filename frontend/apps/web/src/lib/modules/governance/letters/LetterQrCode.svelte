<script lang="ts">
// Crisp SVG QR code renderer for letters using qrcode-generator.
// Supports size (mm), error correction (L/M/Q/H), color, optional center logo, label,
// and free drag-and-drop placement on the letter sheet when `draggable` is enabled.
import qrcode from "qrcode-generator";
import type { LetterQrConfig } from "./LetterStudioTypes";

const {
	config,
	payload,
	draggable = false,
	boundsWidthMm = 165,
	boundsHeightMm = 257,
	onMove,
	onMoveEnd,
}: {
	config: LetterQrConfig;
	payload: string;
	draggable?: boolean;
	boundsWidthMm?: number;
	boundsHeightMm?: number;
	onMove?: (xMm: number, yMm: number) => void;
	onMoveEnd?: () => void;
} = $props();

const encoded = $derived.by(() => {
	const ec = config.error_correction || "M";
	const qr = qrcode(0, ec);
	qr.addData(payload || "https://verifikasi.edutren.id/contoh");
	qr.make();
	const size = qr.getModuleCount();
	let path = "";
	for (let r = 0; r < size; r++) {
		for (let c = 0; c < size; c++) {
			if (qr.isDark(r, c)) path += `M${c} ${r}h1v1h-1z`;
		}
	}
	return { size, path };
});

const justify = $derived(
	config.position === "center"
		? "center"
		: config.position === "right"
			? "flex-end"
			: "flex-start",
);
const isFree = $derived(Boolean(config.free_position));

let cardEl = $state<HTMLDivElement | null>(null);
let dragging = $state(false);
let dragStart = {
	clientX: 0,
	clientY: 0,
	startXmm: 0,
	startYmm: 0,
	pxPerMm: 1,
};

/** The part of the letter on the page the QR is on. A letter of more pages is one box per page. */
function letterPart(): DOMRect | null {
	const parts = [...(cardEl?.closest(".letter")?.getClientRects() ?? [])];
	const left = cardEl?.getBoundingClientRect().left ?? 0;
	return parts.findLast((part) => part.left <= left + 1) ?? parts[0] ?? null;
}

/** Height left for the letter on its first page: the letterhead takes its part. */
function roomMm(): number {
	const first = cardEl?.closest(".letter")?.getClientRects()[0];
	const page = cardEl?.closest(".leaf-window")?.getBoundingClientRect();
	if (!first?.width || !page) return boundsHeightMm;
	return Math.min(boundsHeightMm, ((page.bottom - first.top) / first.width) * boundsWidthMm);
}

function clampCoord(xMm: number, yMm: number): [number, number] {
	const maxX = Math.max(0, boundsWidthMm - config.size_mm);
	const label = config.label ? 4 : 0;
	const maxY = Math.max(0, Math.floor((roomMm() - config.size_mm - label) * 2) / 2);
	const x = Math.round(Math.max(0, Math.min(maxX, xMm)) * 2) / 2;
	const y = Math.round(Math.max(0, Math.min(maxY, yMm)) * 2) / 2;
	return [x, y];
}

// A typed position, too, stays on the page: one below it would print on a second sheet.
$effect(() => {
	if (!draggable || !isFree || dragging || !onMove) return;
	const x = config.x_mm ?? 0;
	const y = config.y_mm ?? 0;
	const [, top] = clampCoord(x, y);
	if (top < y) onMove(x, top);
});

function handlePointerDown(event: PointerEvent) {
	if (!draggable || event.button !== 0 || !cardEl) return;
	const containerRect = letterPart();
	if (!containerRect) return;
	event.preventDefault();
	event.stopPropagation();

	const cardRect = cardEl.getBoundingClientRect();
	const pxPerMm = containerRect.width / Math.max(1, boundsWidthMm);
	const startXmm = isFree
		? (config.x_mm ?? 0)
		: (cardRect.left - containerRect.left) / pxPerMm;
	const startYmm = isFree
		? (config.y_mm ?? 0)
		: (cardRect.top - containerRect.top) / pxPerMm;

	dragStart = {
		clientX: event.clientX,
		clientY: event.clientY,
		startXmm,
		startYmm,
		pxPerMm,
	};
	dragging = true;
	(event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
}

function handlePointerMove(event: PointerEvent) {
	if (!dragging || !onMove) return;
	event.preventDefault();
	const dxMm = (event.clientX - dragStart.clientX) / dragStart.pxPerMm;
	const dyMm = (event.clientY - dragStart.clientY) / dragStart.pxPerMm;
	const [x, y] = clampCoord(dragStart.startXmm + dxMm, dragStart.startYmm + dyMm);
	onMove(x, y);
}

function handlePointerUp(event: PointerEvent) {
	if (!dragging) return;
	dragging = false;
	try {
		(event.currentTarget as HTMLElement).releasePointerCapture(event.pointerId);
	} catch {
		// ignore if capture was already released
	}
	onMoveEnd?.();
}

function handleKeyDown(event: KeyboardEvent) {
	if (!draggable || !onMove || !cardEl) return;
	const step = event.shiftKey ? 5 : 1;
	let dx = 0;
	let dy = 0;
	if (event.key === "ArrowLeft") dx = -step;
	else if (event.key === "ArrowRight") dx = step;
	else if (event.key === "ArrowUp") dy = -step;
	else if (event.key === "ArrowDown") dy = step;
	else return;

	event.preventDefault();
	let baseX = config.x_mm ?? 0;
	let baseY = config.y_mm ?? 0;
	if (!isFree) {
		const cRect = letterPart();
		if (cRect) {
			const qRect = cardEl.getBoundingClientRect();
			const pxPerMm = cRect.width / Math.max(1, boundsWidthMm);
			baseX = (qRect.left - cRect.left) / pxPerMm;
			baseY = (qRect.top - cRect.top) / pxPerMm;
		}
	}
	const [x, y] = clampCoord(baseX + dx, baseY + dy);
	onMove(x, y);
	onMoveEnd?.();
}
</script>

{#if config.show}
	<div
		class="qr-wrap"
		class:free={isFree}
		style:justify-content={isFree ? undefined : justify}
		style:left={isFree ? `${config.x_mm ?? 0}mm` : undefined}
		style:top={isFree ? `${config.y_mm ?? 0}mm` : undefined}
	>
		<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
		<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
		<div
			bind:this={cardEl}
			class="qr-card"
			class:draggable
			class:dragging
			role={draggable ? "application" : undefined}
			tabindex={draggable ? 0 : undefined}
			aria-label={draggable ? "Blok QR (geser dengan mouse atau tombol panah)" : undefined}
			title={draggable ? "Tarik untuk memindahkan QR ke mana saja" : undefined}
			onpointerdown={handlePointerDown}
			onpointermove={handlePointerMove}
			onpointerup={handlePointerUp}
			onpointercancel={handlePointerUp}
			onkeydown={handleKeyDown}
		>
			<div
				class="qr-box"
				style:width="{config.size_mm}mm"
				style:height="{config.size_mm}mm"
			>
				<svg
					viewBox="0 0 {encoded.size} {encoded.size}"
					class="qr-svg"
					shape-rendering="crispEdges"
					role="img"
					aria-label={config.label || "Kode QR verifikasi surat"}
				>
					<rect width={encoded.size} height={encoded.size} fill="#ffffff" />
					<path d={encoded.path} fill={config.color || "#000000"} />
				</svg>
				{#if config.logo_url}
					<img class="qr-logo" src={config.logo_url} alt="" />
				{/if}
			</div>
			{#if config.label}
				<div class="qr-label">{config.label}</div>
			{/if}
		</div>
	</div>
{/if}

<style>
	.qr-wrap {
		display: flex;
		margin-top: 5mm;
		break-inside: avoid;
	}
	.qr-wrap.free {
		position: absolute;
		margin-top: 0;
		z-index: 15;
		display: inline-flex;
	}
	.qr-card {
		display: inline-flex;
		flex-direction: column;
		align-items: center;
		gap: 1mm;
		user-select: none;
	}
	.qr-card.draggable {
		cursor: grab;
		touch-action: none;
		border-radius: 1.2mm;
		/* The frame is drawn outside the code, so the code stays where it will be printed. */
		outline: 0.35mm dashed rgba(15, 118, 110, 0.55);
		outline-offset: 1.3mm;
	}
	.qr-card.draggable:hover,
	.qr-card.draggable:focus-visible {
		outline: 0.5mm solid #0f766e;
	}
	.qr-card.dragging {
		cursor: grabbing;
		outline: 0.55mm solid #0f766e;
		box-shadow: 0 4px 14px rgba(15, 23, 42, 0.18);
	}
	@media print {
		.qr-card.draggable {
			outline: none;
			box-shadow: none;
		}
	}
	.qr-box {
		position: relative;
		padding: 1mm;
		background: #fff;
		border: 0.2mm solid #d1d5db;
		box-sizing: border-box;
		pointer-events: none;
	}
	.qr-svg {
		display: block;
		width: 100%;
		height: 100%;
	}
	.qr-logo {
		position: absolute;
		top: 50%;
		left: 50%;
		width: 24%;
		height: 24%;
		transform: translate(-50%, -50%);
		object-fit: contain;
		background: #fff;
		padding: 0.4mm;
		border-radius: 1mm;
		pointer-events: none;
	}
	.qr-label {
		font-size: 6.5pt;
		color: #374151;
		text-align: center;
		max-width: 40mm;
		line-height: 1.2;
		pointer-events: none;
	}
</style>
