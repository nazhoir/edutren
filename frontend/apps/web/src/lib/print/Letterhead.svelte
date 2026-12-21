<script lang="ts">
// Letterhead (kop) drawn at the top of the first printed page.
import { LINE_SIZES, type Letterhead } from "./profile";

const { letterhead }: { letterhead: Letterhead } = $props();
const left = $derived(letterhead.align === "left");
</script>

<div class="kop" class:kop-left={left}>
	<div class="kop-row">
		{#if letterhead.logo}
			<img class="kop-logo" src={letterhead.logo} alt="" />
		{:else if letterhead.logo_right && !left}
			<span class="kop-logo" aria-hidden="true"></span>
		{/if}
		<div class="kop-text">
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
			<img class="kop-logo" src={letterhead.logo_right} alt="" />
		{:else if letterhead.logo && !left}
			<span class="kop-logo" aria-hidden="true"></span>
		{/if}
	</div>
	{#if letterhead.rule && letterhead.rule !== "none"}
		<div class="kop-rule kop-rule-{letterhead.rule}"></div>
	{/if}
</div>

<style>
	.kop {
		margin-bottom: 6mm;
	}
	.kop-row {
		display: flex;
		align-items: center;
		gap: 4mm;
	}
	.kop-text {
		flex: 1;
		text-align: center;
		line-height: 1.25;
	}
	.kop-left .kop-text {
		text-align: left;
	}
	.kop-logo {
		width: 22mm;
		height: 22mm;
		object-fit: contain;
		flex: none;
	}
	.kop-rule {
		margin-top: 2.5mm;
		border-color: currentColor;
	}
	.kop-rule-single {
		border-top: 0.4mm solid;
	}
	.kop-rule-double {
		border-top: 0.4mm solid;
		border-bottom: 0.4mm solid;
		height: 0.8mm;
	}
	.kop-rule-thick_thin {
		border-top: 1.1mm solid;
		border-bottom: 0.3mm solid;
		height: 0.7mm;
	}
</style>
