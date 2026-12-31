<script lang="ts">
// A report on the letterhead: a few facts, a table or free content, and room for signatures.
import { onMount, type Snippet } from "svelte";
import { dateId } from "../shared/core/format";
import { Banner, Button, Dialog } from "../shared/ui/index";
import { loadPrintProfile } from "./loadProfile";
import PrintSheet from "./PrintSheet.svelte";
import { defaultProfile, resolveLayout } from "./profile";
import { isPending, type ReportTable } from "./report";

const {
	title,
	subtitle = "",
	facts = [],
	table,
	signers = [],
	warning = "",
	children,
	onClose,
}: {
	title: string;
	subtitle?: string;
	facts?: { label: string; text: string }[];
	table?: ReportTable;
	/** Who signs, left to right; none leaves the block out. */
	signers?: string[];
	/** Shown above the preview and not printed. */
	warning?: string;
	children?: Snippet;
	onClose: () => void;
} = $props();

let profile = $state(defaultProfile());
const layout = $derived(resolveLayout(profile, "general"));
const pending = $derived(isPending(table));
const printedOn = dateId(new Date().toISOString(), "long");

onMount(async () => {
	profile = await loadPrintProfile();
});
</script>

<Dialog
	open
	title="Cetak {title.toLowerCase()}"
	description="Untuk menyimpan sebagai PDF, pilih Simpan sebagai PDF di jendela cetak."
	size="lg"
	{onClose}
>
	<div class="space-y-4">
		{#if warning}<Banner tone="warning">{warning}</Banner>{/if}
		{#if pending}<p class="text-sm text-slate-600" role="status">Memuat nama…</p>{/if}
		<PrintSheet {layout} label={title}>
			<div class="title">
				<h3>{title.toUpperCase()}</h3>
				{#if subtitle}<div>{subtitle}</div>{/if}
			</div>
			{#if facts.length}
				<table class="facts">
					<tbody>
						{#each facts as fact (fact.label)}
							<tr><td class="name">{fact.label}</td><td>: {fact.text}</td></tr>
						{/each}
					</tbody>
				</table>
			{/if}
			{#if table}
				<table class="data">
					<thead>
						<tr>
							<th class="right">No</th>
							{#each table.columns as column, index (index)}<th class:right={column.right}>{column.label}</th>{/each}
						</tr>
					</thead>
					<tbody>
						{#each table.rows as cells, index (index)}
							<tr>
								<td class="right">{index + 1}</td>
								{#each cells as cell, at (at)}<td class:right={table.columns[at]?.right}>{cell}</td>{/each}
							</tr>
						{/each}
						{#if table.total}
							<tr class="total">
								<td></td>
								{#each table.total as cell, at (at)}<td class:right={table.columns[at]?.right}>{cell}</td>{/each}
							</tr>
						{/if}
					</tbody>
				</table>
			{/if}
			{@render children?.()}
			{#if signers.length}
				<div class="signs">
					{#each signers as signer, index (signer)}
						<div class="sign">
							<div>{index === signers.length - 1 ? `${layout.place ? `${layout.place}, ` : ""}${printedOn}` : "\u00a0"}</div>
							<div>{signer},</div>
							<div class="line"></div>
						</div>
					{/each}
				</div>
			{:else}
				<div class="printed">Dicetak {printedOn}</div>
			{/if}
		</PrintSheet>
	</div>
	{#snippet footer()}
		<Button onclick={onClose}>Tutup</Button>
		<Button variant="primary" icon="printer" disabled={pending} onclick={() => window.print()}>Cetak atau simpan PDF</Button>
	{/snippet}
</Dialog>

<style>
	.title {
		text-align: center;
		margin-bottom: 5mm;
	}
	.title h3 {
		margin: 0;
	}
	.facts {
		margin-bottom: 4mm;
	}
	.facts td {
		padding: 0.3mm 0;
		vertical-align: top;
	}
	.facts .name {
		width: 45mm;
	}
	.data {
		font-size: 0.8em;
		line-height: 1.3;
	}
	.data th,
	.data td {
		border: 0.2mm solid #000;
		padding: 1mm 1.5mm;
		text-align: left;
		vertical-align: top;
	}
	/* Only as wide as the row number needs. */
	.data tr > :first-child {
		width: 1%;
		white-space: nowrap;
	}
	.data .right {
		text-align: right;
		font-variant-numeric: tabular-nums;
	}
	.data tr {
		break-inside: avoid;
	}
	.total td {
		font-weight: 700;
	}
	.printed {
		margin-top: 4mm;
		font-size: 0.8em;
	}
	.signs {
		display: flex;
		justify-content: space-between;
		margin-top: 8mm;
		break-inside: avoid;
	}
	.sign {
		width: 60mm;
	}
	.sign:only-child {
		margin-left: auto;
	}
	.line {
		height: 22mm;
		border-bottom: 0.2mm solid #000;
	}
</style>
