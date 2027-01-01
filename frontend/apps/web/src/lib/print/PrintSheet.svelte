<script lang="ts">
// A printable document: an on-screen preview scaled to fit its container, plus a copy
// moved to <body> that is the only thing the browser prints. Paper size and margins
// come from the workspace print profile through `@page`; the paper is always black on
// white so the dark theme never reaches print.
import type { Snippet } from "svelte";
import Letterhead from "./Letterhead.svelte";
import { pageRule, type ResolvedLayout } from "./profile";

let {
	layout,
	children,
	letterhead = true,
	label = "Pratinjau cetak",
	maxScale = 1,
	zoom = 1,
	paged = false,
	headerText = "",
	footerText = "",
	showPageNumbers = false,
	pages = $bindable(1),
	fitHeight = false,
	preview = true,
}: {
	layout: ResolvedLayout;
	children: Snippet;
	/** Draw the letterhead on top (when the profile has one). */
	letterhead?: boolean;
	label?: string;
	maxScale?: number;
	zoom?: number;
	/** Cut the content into pages here instead of leaving that to the browser: preview and paper then
	 *  break at the same place, and every page can carry the texts below and its number. */
	paged?: boolean;
	headerText?: string;
	footerText?: string;
	showPageNumbers?: boolean;
	/** How many pages the content takes; only counted when `paged`. */
	pages?: number;
	/** Paper from a roll: the page ends where the content ends. */
	fitHeight?: boolean;
	/** Off when the page already shows the content its own way; only the printed copy is made. */
	preview?: boolean;
} = $props();

const MM = 96 / 25.4;
let available = $state(0);
let paperHeight = $state(0);
let rollHeight = $state(0);
const paperWidth = $derived(layout.widthMm * MM);
const baseScale = $derived(
	available > 0 ? Math.min(maxScale, (available - 2) / paperWidth) : 1,
);
const scale = $derived(Math.max(0.25, Math.min(2, baseScale * zoom)));
const page = $derived.by(() => {
	// Pages cut here hold their own margins.
	if (paged) return { ...layout, margin: { top: 0, right: 0, bottom: 0, left: 0 } };
	if (fitHeight && rollHeight) return { ...layout, heightMm: Math.ceil(rollHeight / MM) + 1 };
	return layout;
});
// The preview is hidden while printing and then measures 0, which is no valid paper size.
$effect(() => {
	if (paperHeight > 0) rollHeight = paperHeight;
});
const styleTag = $derived(
	`<style>${pageRule(page)} @media print { html, body { background: #fff !important; } }</style>`,
);

/** One full page in both copies, so a page footer stands at the bottom on paper too. The printed one
 *  is a little shorter: a rounding difference must not start an empty page. */
function minHeight(screen: boolean): string | undefined {
	if (fitHeight) return undefined;
	return `${screen ? layout.heightMm : textHeight}mm`;
}

/** The part of the page inside its margins. */
const textWidth = $derived(Math.max(1, layout.widthMm - layout.margin.left - layout.margin.right));
const textHeight = $derived(
	Math.max(0, layout.heightMm - layout.margin.top - layout.margin.bottom - 0.5),
);

/** Between two pages of the flow; wider than what may stick out of a page, such as a stamp. */
const PAGE_GAP_MM = 60;

/** Counts the pages of a flow again whenever its content or its paper changes. */
function countPages(flow: HTMLElement) {
	let frame = 0;
	const count = () => {
		frame = 0;
		const gap = PAGE_GAP_MM * MM;
		if (flow.clientWidth)
			pages = Math.max(1, Math.round((flow.scrollWidth + gap) / (flow.clientWidth + gap)));
	};
	const again = () => {
		frame ||= requestAnimationFrame(count);
	};
	const content = new MutationObserver(again);
	content.observe(flow, { subtree: true, childList: true, characterData: true, attributes: true });
	const size = new ResizeObserver(again);
	size.observe(flow);
	flow.addEventListener("load", again, true);
	void document.fonts?.ready.then(again);
	return {
		destroy() {
			cancelAnimationFrame(frame);
			content.disconnect();
			size.disconnect();
			flow.removeEventListener("load", again, true);
		},
	};
}

function portal(node: HTMLElement) {
	document.body.appendChild(node);
	return {
		destroy() {
			node.remove();
		},
	};
}
</script>

<svelte:head>
	<!-- eslint-disable-next-line svelte/no-at-html-tags -->
	{@html styleTag}
</svelte:head>

{#snippet body()}
	{#if letterhead && layout.letterhead}
		<Letterhead letterhead={layout.letterhead} />
	{/if}
	<div class="sheet-body">
		{@render children()}
	</div>
{/snippet}

<!-- One page of the flow. Every page holds the whole flow and shows its own part of it. -->
{#snippet leaf(index: number, counting = false)}
	<div
		class="sheet"
		style:font-family={layout.fontStack}
		style:font-size="{layout.fontSizePt}pt"
		style:line-height={layout.lineHeight}
		style:width="{textWidth}mm"
		style:height="{textHeight}mm"
		style:margin="{layout.margin.top}mm {layout.margin.right}mm 0 {layout.margin.left}mm"
	>
		{#if headerText}
			<div class="sheet-running-header">{headerText}</div>
		{/if}
		<div class="leaf-window">
			{#if counting}
				<div class="leaf-flow" style:column-gap="{PAGE_GAP_MM}mm" use:countPages>{@render body()}</div>
			{:else}
				<div
					class="leaf-flow"
					style:column-gap="{PAGE_GAP_MM}mm"
					style:left="{-index * (textWidth + PAGE_GAP_MM)}mm"
				>{@render body()}</div>
			{/if}
		</div>
		{#if footerText || showPageNumbers}
			<div class="sheet-running-footer">
				<span>{footerText}</span>
				{#if showPageNumbers}<span class="shrink-0">Halaman {index + 1} dari {pages}</span>{/if}
			</div>
		{/if}
	</div>
{/snippet}

{#snippet paper(screen: boolean)}
	{#if paged}
		{#each { length: pages }, index (index)}
			<div
				class="leaf {screen ? 'mb-4 shadow-md last:mb-0' : ''}"
				style:width="{layout.widthMm}mm"
				style:height="{screen ? layout.heightMm : layout.heightMm - 0.5}mm"
			>
				{@render leaf(index)}
			</div>
		{/each}
	{:else}
		<div
			class="sheet"
			style:font-family={layout.fontStack}
			style:font-size="{layout.fontSizePt}pt"
			style:line-height={layout.lineHeight}
			style:width={screen ? `${layout.widthMm}mm` : undefined}
			style:min-height={minHeight(screen)}
			style:padding={screen
				? `${layout.margin.top}mm ${layout.margin.right}mm ${layout.margin.bottom}mm ${layout.margin.left}mm`
				: undefined}
		>
			{@render body()}
		</div>
	{/if}
{/snippet}

{#if preview}
<div class="rounded-xl border border-slate-200 bg-slate-100 p-2 sm:p-4">
	<div class="w-full" bind:clientWidth={available}></div>
	<div
		class="mx-auto overflow-hidden"
		style:width="{paperWidth * scale}px"
		style:height="{paperHeight * scale}px"
		role="img"
		aria-label={label}
	>
		<div
			class="origin-top-left {paged ? '' : 'shadow-md'}"
			style:transform="scale({scale})"
			style:width="{paperWidth}px"
			bind:clientHeight={paperHeight}
		>
			{@render paper(true)}
		</div>
	</div>
</div>
{/if}

<div class="edutren-print-root" use:portal aria-hidden="true">
	{@render paper(false)}
</div>

{#if paged}
	<!-- Laid out but never seen: the preview may be hidden, and the printed copy has no size on screen. -->
	<div class="edutren-page-count" use:portal aria-hidden="true" inert>
		{@render leaf(0, true)}
	</div>
{/if}

<style>
	.sheet {
		display: flex;
		flex-direction: column;
		box-sizing: border-box;
		background: #fff;
		color: #000;
		color-scheme: light;
		overflow-wrap: anywhere;
		/* The preview sits inside a dialog or panel, the printed copy in <body>: neither may hand its
		   own text style down, and shading shown in the preview is printed too. */
		font-weight: 400;
		font-style: normal;
		letter-spacing: normal;
		text-align: left;
		text-transform: none;
		white-space: normal;
		text-rendering: geometricPrecision;
		print-color-adjust: exact;
		-webkit-print-color-adjust: exact;
	}
	/* Headings take the font of the print settings, not the display font of the app. */
	.sheet :global(:is(h1, h2, h3)) {
		font-family: inherit;
		letter-spacing: inherit;
	}
	.sheet-body {
		flex: 1;
	}
	/* The whole paper, margins included, on screen and in print. What lies outside it must not count
	   as overflow: the browser would shrink the print to make it fit. */
	.leaf {
		display: flow-root;
		overflow: hidden;
		background: #fff;
		break-inside: avoid;
	}
	.leaf:not(:last-child) {
		break-after: page;
	}
	.leaf-window {
		position: relative;
		flex: 1;
		min-height: 0;
		/* A stamp may stick out of the text; the next page of the flow may not show. */
		clip-path: inset(-10mm -25mm -5mm);
	}
	.leaf-flow {
		position: absolute;
		top: 0;
		left: 0;
		width: 100%;
		height: 100%;
		columns: 1;
		column-fill: auto;
	}
	/* A browser repeats these on every page, but only in print: the pages would then hold less than
	   was counted on screen, and the end of the document would be lost. */
	.leaf-flow :global(:is(thead, tfoot)) {
		display: table-row-group;
	}
	:global(.edutren-page-count) {
		position: fixed;
		top: 0;
		left: -9999px;
		visibility: hidden;
	}
	.sheet-running-header {
		font-size: 0.72em;
		color: #4b5563;
		text-align: center;
		margin-bottom: 3mm;
		padding-bottom: 1mm;
		border-bottom: 0.15mm solid #d1d5db;
	}
	.sheet-running-footer {
		display: flex;
		justify-content: space-between;
		gap: 4mm;
		font-size: 0.72em;
		color: #4b5563;
		margin-top: 6mm;
		padding-top: 1.5mm;
		border-top: 0.15mm solid #d1d5db;
	}
	.sheet :global(.page-break) {
		break-before: page;
		border-top: 1px dashed #94a3b8;
		margin: 4mm 0;
	}
	@media print {
		.sheet :global(.page-break) {
			border: 0;
			margin: 0;
			height: 0;
		}
	}
	.sheet .leaf-flow :global(.page-break) {
		break-before: column;
		border: 0;
		margin: 0;
		height: 0;
	}
	.sheet :global(p) {
		margin: 0 0 0.6em;
	}
	.sheet :global(table) {
		border-collapse: collapse;
		width: 100%;
	}
	.sheet :global(ul),
	.sheet :global(ol) {
		margin: 0 0 0.6em;
		padding-left: 1.4em;
	}
	.sheet :global(ul) {
		list-style: disc;
	}
	.sheet :global(ol) {
		list-style: decimal;
	}
	.sheet :global(h3) {
		font-size: 1.15em;
		font-weight: 700;
		margin: 0 0 0.4em;
	}
	.sheet :global(h4) {
		font-weight: 700;
		margin: 0 0 0.3em;
	}
	:global(.edutren-print-root) {
		display: none;
	}
	/* This stylesheet stays loaded after the sheet is gone. Without `:has`, a page that prints itself
	   would then come out blank. */
	@media print {
		:global(body:has(> .edutren-print-root) > *:not(.edutren-print-root)) {
			display: none !important;
		}
		:global(.edutren-print-root) {
			display: block;
		}
	}
</style>
