<script lang="ts">
// A printable document: an on-screen preview scaled to fit its container, plus a copy
// moved to <body> that is the only thing the browser prints. Paper size and margins
// come from the workspace print profile through `@page`; the paper is always black on
// white so the dark theme never reaches print.
import type { Snippet } from "svelte";
import Letterhead from "./Letterhead.svelte";
import { pageRule, type ResolvedLayout } from "./profile";

const {
	layout,
	children,
	letterhead = true,
	label = "Pratinjau cetak",
	maxScale = 1,
	zoom = 1,
	headerText = "",
	footerText = "",
	showPageNumbers = false,
	pageNumberLabel = "Halaman 1",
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
	headerText?: string;
	footerText?: string;
	showPageNumbers?: boolean;
	pageNumberLabel?: string;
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
const page = $derived(
	fitHeight && rollHeight ? { ...layout, heightMm: Math.ceil(rollHeight / MM) + 1 } : layout,
);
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
	const { top, bottom } = layout.margin;
	return `${screen ? layout.heightMm : Math.max(0, layout.heightMm - top - bottom - 0.5)}mm`;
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

{#snippet paper(screen: boolean)}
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
		{#if headerText}
			<div class="sheet-running-header">{headerText}</div>
		{/if}
		{#if letterhead && layout.letterhead}
			<Letterhead letterhead={layout.letterhead} />
		{/if}
		<div class="sheet-body">
			{@render children()}
		</div>
		{#if footerText || showPageNumbers}
			<div class="sheet-running-footer">
				<span>{footerText}</span>
				{#if showPageNumbers}<span>{pageNumberLabel}</span>{/if}
			</div>
		{/if}
	</div>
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
			class="origin-top-left shadow-md"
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
