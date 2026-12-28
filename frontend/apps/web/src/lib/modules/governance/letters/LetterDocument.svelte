<script lang="ts">
// Printed letter layout: date, metadata, recipient, sanitized rich body (with explicit
// page breaks and merge variables), multi-signer blocks (signature PNG + stamp overlay),
// and customizable QR verification block.
import { longDate } from "../../../print/profile";
import { fillMergeFields, sanitizeLetterHtml } from "../../../print/sanitize";
import LetterQrCode from "./LetterQrCode.svelte";
import type { LetterQrConfig, SignerBlock } from "./LetterStudioTypes";

export interface LetterView {
	letter_number?: string | null;
	title: string;
	recipient?: string | null;
	recipient_role?: string | null;
	recipient_address?: string | null;
	letter_date?: string | null;
	body: string;
	attachment?: string | null;
	classification_code?: string | null;
}

const {
	letter,
	place = "",
	institution = "",
	signerRole = "",
	signerName = "",
	signers = [],
	signerLayout = "side_by_side",
	signerGapMm = 8,
	qrConfig = null,
	verifyUrl = "",
	qrDraggable = false,
	contentWidthMm = 165,
	contentHeightMm = 257,
	onQrMove,
	onQrMoveEnd,
	extraFields = {},
}: {
	letter: LetterView;
	place?: string;
	institution?: string;
	signerRole?: string;
	signerName?: string;
	signers?: SignerBlock[];
	signerLayout?: "side_by_side" | "stacked";
	signerGapMm?: number;
	qrConfig?: LetterQrConfig | null;
	verifyUrl?: string;
	qrDraggable?: boolean;
	contentWidthMm?: number;
	contentHeightMm?: number;
	onQrMove?: (xMm: number, yMm: number) => void;
	onQrMoveEnd?: () => void;
	extraFields?: Record<string, string>;
} = $props();

const effectiveSigners = $derived<SignerBlock[]>(
	signers.length
		? signers
		: [
				{
					id: "default-signer",
					opening_phrase: "",
					role_title: signerRole || "Kepala Lembaga",
					full_name: signerName || "(nama penandatangan)",
					identity_label: "NIP",
					identity_number: "",
					rank_title: "",
					signature_url: "",
					signature_height_mm: 18,
					stamp_url: "",
					stamp_size_mm: 24,
					stamp_offset_x_mm: -14,
					stamp_offset_y_mm: -6,
					extra_info: "",
					align: "right",
				},
			],
);

const firstSignerName = $derived(
	effectiveSigners[0]?.full_name && effectiveSigners[0].full_name !== "(nama penandatangan)"
		? effectiveSigners[0].full_name
		: "",
);
const dateText = $derived(longDate(letter.letter_date ?? new Date()));
const number = $derived(letter.letter_number?.trim() || ".../.../...");
const bodyWithBreaks = $derived(
	(letter.body || "")
		.replaceAll("[PAGE_BREAK]", '<hr class="page-break">')
		.replaceAll("<!--pagebreak-->", '<hr class="page-break">'),
);
const html = $derived(
	fillMergeFields(sanitizeLetterHtml(bodyWithBreaks), {
		nama_penerima: letter.recipient ?? "",
		jabatan_penerima: letter.recipient_role ?? "",
		alamat_penerima: letter.recipient_address ?? "",
		tanggal_surat: dateText,
		nomor_surat: letter.letter_number ?? "",
		perihal: letter.title ?? "",
		lampiran: letter.attachment || "-",
		kode_surat: letter.classification_code ?? "",
		nama_organisasi: institution,
		nama_penandatangan: firstSignerName,
		// Legacy aliases
		tujuan: letter.recipient ?? "",
		tanggal: dateText,
		lembaga: institution,
		nama: letter.recipient ?? "",
		...extraFields,
	}),
);

function alignJustify(align: "left" | "center" | "right"): string {
	if (align === "left") return "flex-start";
	if (align === "center") return "center";
	return "flex-end";
}
</script>

<div
	class="letter"
	style:min-height={qrDraggable ? `${contentHeightMm}mm` : undefined}
>
	<div class="letter-date">{place ? `${place}, ` : ""}{dateText}</div>
	<table class="letter-meta">
		<tbody>
			<tr><td>Nomor</td><td>:</td><td>{number}</td></tr>
			<tr><td>Lampiran</td><td>:</td><td>{letter.attachment || "-"}</td></tr>
			<tr><td>Perihal</td><td>:</td><td><strong>{letter.title || "..."}</strong></td></tr>
		</tbody>
	</table>
	{#if letter.recipient}
		<div class="letter-to">
			<div>Yth. {letter.recipient}</div>
			{#if letter.recipient_role}<div>{letter.recipient_role}</div>{/if}
			<div>{letter.recipient_address || "di Tempat"}</div>
		</div>
	{/if}
	<!-- Sanitized by sanitizeLetterHtml: allow-listed tags & safe base64 images only. -->
	<div class="letter-body">{@html html}</div>

	<div
		class="letter-signers"
		class:stacked={signerLayout === "stacked"}
		style:gap="{signerGapMm}mm"
		style:justify-content={effectiveSigners.length === 1
			? alignJustify(effectiveSigners[0].align)
			: signerLayout === "side_by_side"
				? "space-between"
				: undefined}
	>
		{#each effectiveSigners as sg (sg.id)}
			<div
				class="signer-block"
				style:align-self={signerLayout === "stacked" ? alignJustify(sg.align) : undefined}
				style:text-align={signerLayout === "stacked" ? sg.align : "center"}
			>
				{#if sg.opening_phrase}<div class="signer-opening">{sg.opening_phrase}</div>{/if}
				<div class="signer-role">{sg.role_title || "Pejabat"}</div>
				<div class="signer-sig-area" style:min-height="{Math.max(14, sg.signature_height_mm)}mm">
					{#if sg.stamp_url}
						<img
							src={sg.stamp_url}
							alt=""
							class="signer-stamp"
							style:width="{sg.stamp_size_mm}mm"
							style:height="{sg.stamp_size_mm}mm"
							style:transform="translate({sg.stamp_offset_x_mm}mm, {sg.stamp_offset_y_mm}mm)"
						/>
					{/if}
					{#if sg.signature_url}
						<img
							src={sg.signature_url}
							alt="Tanda tangan {sg.full_name}"
							class="signer-img"
							style:height="{sg.signature_height_mm}mm"
						/>
					{/if}
				</div>
				<div class="signer-name">{sg.full_name || "(nama penandatangan)"}</div>
				{#if sg.rank_title}<div class="signer-meta">{sg.rank_title}</div>{/if}
				{#if sg.identity_number}
					<div class="signer-meta">{sg.identity_label || "NIP"}. {sg.identity_number}</div>
				{/if}
				{#if sg.extra_info}<div class="signer-extra">{sg.extra_info}</div>{/if}
			</div>
		{/each}
	</div>

	{#if qrConfig && qrConfig.show && verifyUrl}
		<LetterQrCode
			config={qrConfig}
			payload={verifyUrl}
			draggable={qrDraggable}
			boundsWidthMm={contentWidthMm}
			boundsHeightMm={contentHeightMm}
			onMove={onQrMove}
			onMoveEnd={onQrMoveEnd}
		/>
	{/if}
</div>

<style>
	.letter {
		position: relative;
	}
	.letter-date {
		text-align: right;
		margin-bottom: 0.8em;
	}
	.letter-meta {
		border-collapse: collapse;
		margin-bottom: 1em;
		width: auto !important;
	}
	.letter-meta td {
		padding: 0 0.4em 0 0;
		vertical-align: top;
	}
	.letter-meta td:first-child {
		min-width: 5.5em;
	}
	.letter-to {
		margin-bottom: 1em;
	}
	.letter-body :global(td),
	.letter-body :global(th) {
		border: 0.2mm solid #000;
		padding: 0.15em 0.4em;
	}
	.letter-body :global(img) {
		max-width: 100%;
		height: auto;
	}
	.letter-signers {
		margin-top: 1.8em;
		display: flex;
		flex-wrap: wrap;
		align-items: flex-start;
		break-inside: avoid;
	}
	.letter-signers.stacked {
		flex-direction: column;
	}
	.signer-block {
		position: relative;
		min-width: 48mm;
		max-width: 72mm;
		break-inside: avoid;
		page-break-inside: avoid;
	}
	.signer-opening {
		margin-bottom: 0.15em;
	}
	.signer-role {
		margin-bottom: 0.4em;
	}
	.signer-sig-area {
		position: relative;
		display: flex;
		align-items: center;
		justify-content: center;
		margin: 0.2em 0;
	}
	.signer-img {
		position: relative;
		z-index: 2;
		max-width: 100%;
		object-fit: contain;
	}
	.signer-stamp {
		position: absolute;
		z-index: 1;
		opacity: 0.78;
		object-fit: contain;
		pointer-events: none;
	}
	.signer-name {
		font-weight: 700;
		text-decoration: underline;
	}
	.signer-meta {
		font-size: 0.88em;
		line-height: 1.25;
	}
	.signer-extra {
		font-size: 0.82em;
		color: #374151;
		margin-top: 0.15em;
	}
</style>
