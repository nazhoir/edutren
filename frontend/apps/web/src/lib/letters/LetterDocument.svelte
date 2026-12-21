<script lang="ts">
// The body of a printed letter: number, subject, recipient, sanitized content, and the
// signature block. Used by the editor preview and the print panel of saved letters.
import { longDate } from "../print/profile";
import { fillMergeFields, sanitizeLetterHtml } from "../print/sanitize";

export interface LetterView {
	letter_number?: string | null;
	title: string;
	recipient?: string | null;
	letter_date?: string | null;
	body: string;
	attachment?: string | null;
}

const {
	letter,
	place = "",
	institution = "",
	signerRole = "",
	signerName = "",
	extraFields = {},
}: {
	letter: LetterView;
	place?: string;
	institution?: string;
	signerRole?: string;
	signerName?: string;
	extraFields?: Record<string, string>;
} = $props();

const dateText = $derived(longDate(letter.letter_date ?? new Date()));
const number = $derived(letter.letter_number?.trim() || "…/…/…");
const html = $derived(
	fillMergeFields(sanitizeLetterHtml(letter.body), {
		tujuan: letter.recipient ?? "",
		tanggal: dateText,
		nomor_surat: letter.letter_number ?? "",
		lembaga: institution,
		...extraFields,
	}),
);
</script>

<div class="letter">
	<div class="letter-date">{place ? `${place}, ` : ""}{dateText}</div>
	<table class="letter-meta">
		<tbody>
			<tr><td>Nomor</td><td>:</td><td>{number}</td></tr>
			<tr><td>Lampiran</td><td>:</td><td>{letter.attachment || "-"}</td></tr>
			<tr><td>Perihal</td><td>:</td><td><strong>{letter.title || "…"}</strong></td></tr>
		</tbody>
	</table>
	{#if letter.recipient}
		<div class="letter-to">
			<div>Yth. {letter.recipient}</div>
			<div>di Tempat</div>
		</div>
	{/if}
	<!-- Sanitized by sanitizeLetterHtml: allow-listed tags only, values escaped. -->
	<div class="letter-body">{@html html}</div>
	<div class="letter-sign">
		<div>{signerRole || "Kepala Lembaga"},</div>
		<div class="letter-sign-space"></div>
		<div class="letter-sign-name">{signerName || "(nama penandatangan)"}</div>
	</div>
</div>

<style>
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
	.letter-sign {
		margin-top: 1.6em;
		margin-left: 55%;
		break-inside: avoid;
	}
	.letter-sign-space {
		height: 4.5em;
	}
	.letter-sign-name {
		font-weight: 700;
		text-decoration: underline;
	}
</style>
