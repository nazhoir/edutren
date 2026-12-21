<script lang="ts">
// Letterhead (kop) drawn at the top of the first printed page.
// Supports manual mode (logo + customizable text lines + divider) and full image mode.
import { LINE_SIZES, type Letterhead } from "./profile";

const { letterhead }: { letterhead: Letterhead } = $props();
const left = $derived(letterhead.align === "left");
const right = $derived(letterhead.align === "right");
const isImageMode = $derived(letterhead.mode === "image" && Boolean(letterhead.header_image));
const logoSize = $derived(letterhead.logo_size_mm ?? 22);
const offsetX = $derived(letterhead.logo_offset_x_mm ?? 0);
const offsetY = $derived(letterhead.logo_offset_y_mm ?? 0);
const textColor = $derived(letterhead.text_color ?? "#000000");
const ruleColor = $derived(letterhead.rule_color ?? "#000000");
const ruleThick = $derived(letterhead.rule_thickness_mm ?? 0.5);
const textLineHeight = $derived(letterhead.line_height ?? 1.25);
</script>

<div class="kop" class:kop-left={left} class:kop-right={right}>
	{#if isImageMode}
		<div class="kop-img-wrap">
			<img
				src={letterhead.header_image}
				alt="Kop surat"
				class="kop-banner"
				style:height={letterhead.header_height_mm ? `${letterhead.header_height_mm}mm` : "auto"}
				style:width={letterhead.header_width_mm ? `${letterhead.header_width_mm}mm` : "100%"}
			/>
		</div>
	{:else}
		<div class="kop-row" style:justify-content={letterhead.logo_align === "center" ? "center" : undefined}>
			{#if letterhead.logo}
				<img
					class="kop-logo"
					src={letterhead.logo}
					alt=""
					style:width="{logoSize}mm"
					style:height="{logoSize}mm"
					style:transform="translate({offsetX}mm, {offsetY}mm)"
				/>
			{:else if letterhead.logo_right && !left && !right}
				<span class="kop-logo" aria-hidden="true" style:width="{logoSize}mm" style:height="{logoSize}mm"></span>
			{/if}
			<div class="kop-text" style:color={textColor} style:line-height={textLineHeight}>
				{#each letterhead.lines as line, index (index)}
					<div
						style:font-size="{LINE_SIZES[line.size ?? 'md'].pt}pt"
						style:font-weight={line.bold ? 700 : 400}
					>
						{line.text}
					</div>
				{/each}
			</div>
			{#if letterhead.logo_right}
				<img
					class="kop-logo"
					src={letterhead.logo_right}
					alt=""
					style:width="{logoSize}mm"
					style:height="{logoSize}mm"
				/>
			{:else if letterhead.logo && !left && !right}
				<span class="kop-logo" aria-hidden="true" style:width="{logoSize}mm" style:height="{logoSize}mm"></span>
			{/if}
		</div>
	{/if}
	{#if letterhead.rule && letterhead.rule !== "none"}
		<div
			class="kop-rule kop-rule-{letterhead.rule}"
			style:border-color={ruleColor}
			style:border-top-width="{letterhead.rule === 'thick_thin' ? ruleThick * 1.8 : ruleThick}mm"
			style:border-bottom-width={letterhead.rule === "single" ? "0" : `${letterhead.rule === "thick_thin" ? Math.max(0.25, ruleThick * 0.55) : ruleThick}mm`}
		></div>
	{/if}
</div>

<style>
	.kop {
		margin-bottom: 6mm;
	}
	.kop-img-wrap {
		display: flex;
		justify-content: center;
	}
	.kop-banner {
		max-width: 100%;
		object-fit: contain;
		display: block;
	}
	.kop-row {
		display: flex;
		align-items: center;
		gap: 4mm;
	}
	.kop-text {
		flex: 1;
		text-align: center;
	}
	.kop-left .kop-text {
		text-align: left;
	}
	.kop-right .kop-text {
		text-align: right;
	}
	.kop-logo {
		object-fit: contain;
		flex: none;
	}
	.kop-rule {
		margin-top: 2.5mm;
	}
	.kop-rule-single {
		border-top-style: solid;
	}
	.kop-rule-double {
		border-top-style: solid;
		border-bottom-style: solid;
		height: 0.9mm;
	}
	.kop-rule-thick_thin {
		border-top-style: solid;
		border-bottom-style: solid;
		height: 0.8mm;
	}
</style>
