<script lang="ts">
// Crisp SVG QR code renderer for letters using qrcode-generator.
// Supports size (mm), error correction (L/M/Q/H), color, optional center logo, and label.
import qrcode from "qrcode-generator";
import type { LetterQrConfig } from "./LetterStudioTypes";

const {
	config,
	payload,
}: {
	config: LetterQrConfig;
	payload: string;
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
</script>

{#if config.show}
	<div class="qr-wrap" style:justify-content={justify}>
		<div class="qr-card">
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
	.qr-card {
		display: inline-flex;
		flex-direction: column;
		align-items: center;
		gap: 1mm;
	}
	.qr-box {
		position: relative;
		padding: 1mm;
		background: #fff;
		border: 0.2mm solid #d1d5db;
		box-sizing: border-box;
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
	}
	.qr-label {
		font-size: 6.5pt;
		color: #374151;
		text-align: center;
		max-width: 40mm;
		line-height: 1.2;
	}
</style>
