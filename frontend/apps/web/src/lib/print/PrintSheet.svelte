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
}: {
	layout: ResolvedLayout;
	children: Snippet;
	/** Draw the letterhead on top (when the profile has one). */
	letterhead?: boolean;
	label?: string;
	maxScale?: number;
} = $props();

const MM = 96 / 25.4;
let available = $state(0);
let paperHeight = $state(0);
const paperWidth = $derived(layout.widthMm * MM);
const scale = $derived(
	available > 0 ? Math.min(maxScale, (available - 2) / paperWidth) : 1,
);
const styleTag = $derived(
	`<style>${pageRule(layout)} @media print { html, body { background: #fff !important; } }</style>`,
);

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
		style:min-height={screen ? `${layout.heightMm}mm` : undefined}
		style:padding={screen
			? `${layout.margin.top}mm ${layout.margin.right}mm ${layout.margin.bottom}mm ${layout.margin.left}mm`
			: undefined}
	>
		{#if letterhead && layout.letterhead}
			<Letterhead letterhead={layout.letterhead} />
		{/if}
		{@render children()}
	</div>
{/snippet}

<div class="rounded-xl border border-slate-200 bg-slate-100 p-2 sm:p-4" bind:clientWidth={available}>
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

<div class="edutren-print-root" use:portal aria-hidden="true">
	{@render paper(false)}
</div>

<style>
	.sheet {
		box-sizing: border-box;
		background: #fff;
		color: #000;
		color-scheme: light;
		overflow-wrap: anywhere;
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
	@media print {
		:global(body > *:not(.edutren-print-root)) {
			display: none !important;
		}
		:global(.edutren-print-root) {
			display: block;
		}
	}
</style>
