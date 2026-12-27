<script lang="ts">
// Choose what to print, look at it, then print or save it as PDF.
import { onMount } from "svelte";
import Letterhead from "../../../../print/Letterhead.svelte";
import { loadPrintProfile } from "../../../../print/loadProfile";
import PrintSheet from "../../../../print/PrintSheet.svelte";
import {
	defaultProfile,
	longDate,
	type PrintProfile,
} from "../../../../print/profile";
import { controlClass } from "../../../../shared/ui/form/control";
import { Button, Dialog, EmptyState } from "../../../../shared/ui/index";
import SchoolTable from "./SchoolTable.svelte";
import type { Board } from "./timetable";
import {
	type CellStyle,
	classTables,
	codeList,
	outsideText,
	type PrintScope,
	timetableLayout,
	weekPages,
	withTeachingDays,
} from "./timetablePrint";
import WeekTable from "./WeekTable.svelte";

const {
	board: saved,
	periodName,
	start,
	groupId,
	teacherId,
	onClose,
}: {
	board: Board;
	periodName: string;
	/** What the board shows now; that is most likely what should be printed. */
	start: "class" | "teacher";
	groupId: string;
	teacherId: string;
	onClose: () => void;
} = $props();

const SCOPES: [PrintScope, string][] = [
	["school", "Satu lembaga"],
	["class", "Per kelas"],
	["teacher", "Per guru"],
];
const STYLES: [CellStyle, string][] = [
	["codes", "Kode, dengan daftar kode di bawah tabel"],
	["names", "Nama mapel dan guru"],
];

// svelte-ignore state_referenced_locally
let scope = $state<PrintScope>(start);
let style = $state<CellStyle>("codes");
// svelte-ignore state_referenced_locally
let only = $state({ class: groupId, teacher: teacherId });
let profile = $state<PrintProfile>(defaultProfile());

const board = $derived(withTeachingDays(saved));
const layout = $derived(timetableLayout(profile));
const tables = $derived(classTables(board.groups, style, layout));
const choices = $derived(scope === "school" ? [] : weekPages(board, scope));
const pages = $derived(
	scope === "school" ? [] : weekPages(board, scope, only[scope]),
);
const empty = $derived(
	board.entries.length === 0 || (scope !== "school" && pages.length === 0),
);
const codes = $derived(codeList(board, board.entries));
const printedOn = longDate(new Date());

onMount(async () => {
	profile = await loadPrintProfile();
});
</script>

{#snippet head(title: string)}
	{#if layout.letterhead}<Letterhead letterhead={layout.letterhead} />{/if}
	<div class="title">
		<h1>{title}</h1>
		<p>{periodName}. Dicetak {printedOn}.</p>
	</div>
{/snippet}

{#snippet outside(rows: string[])}
	{#if rows.length}
		<div class="outside">
			<strong>Di luar jam pelajaran</strong>
			<ul>{#each rows as row, i (i)}<li>{row}</li>{/each}</ul>
		</div>
	{/if}
{/snippet}

{#snippet list(title: string, rows: { code: string; name: string }[])}
	{#if rows.length}
		<div class="codes">
			<h2>{title}</h2>
			<dl>
				{#each rows as row, i (i)}<div><dt>{row.code}</dt><dd>{row.name}</dd></div>{/each}
			</dl>
		</div>
	{/if}
{/snippet}

<Dialog
	open
	size="xl"
	title="Cetak jadwal"
	description="Untuk menyimpan sebagai PDF, pilih Simpan sebagai PDF di jendela cetak."
	{onClose}
>
	<div class="space-y-4">
		<div class="grid gap-4 sm:grid-cols-2">
			<fieldset>
				<legend class="mb-1 text-sm font-medium text-slate-700">Yang dicetak</legend>
				<div class="flex flex-wrap gap-x-6">
					{#each SCOPES as [key, label] (key)}
						<label class="flex min-h-11 cursor-pointer items-center gap-2 text-sm text-slate-900">
							<input type="radio" name="print-scope" class="size-5 cursor-pointer accent-teal-700" checked={scope === key} onchange={() => (scope = key)} />
							{label}
						</label>
					{/each}
				</div>
			</fieldset>
			{#if scope === "school"}
				<fieldset>
					<legend class="mb-1 text-sm font-medium text-slate-700">Isi kotak</legend>
					{#each STYLES as [key, label] (key)}
						<label class="flex min-h-11 cursor-pointer items-center gap-2 text-sm text-slate-900">
							<input type="radio" name="print-style" class="size-5 cursor-pointer accent-teal-700" checked={style === key} onchange={() => (style = key)} />
							{label}
						</label>
					{/each}
				</fieldset>
			{:else}
				{@const kind = scope}
				<label class="block text-sm">
					<span class="mb-1 block font-medium text-slate-700">{kind === "class" ? "Kelas" : "Guru"}</span>
					<select class={controlClass} bind:value={only[kind]}>
						<option value="">{kind === "class" ? "Semua kelas" : "Semua guru"} ({choices.length} halaman)</option>
						{#each choices as choice (choice.id)}<option value={choice.id}>{choice.title}</option>{/each}
						{#if only[kind] && !choices.some((c) => c.id === only[kind]) && pages[0]}
							<option value={only[kind]}>{pages[0].title}</option>
						{/if}
					</select>
				</label>
			{/if}
		</div>
		{#if empty}
			<EmptyState compact icon="calendar" title="Belum ada jadwal untuk dicetak" description="Isi jadwal semester ini dulu, lalu buka lagi halaman cetak." />
		{:else}
			<PrintSheet {layout} letterhead={false} label="Pratinjau jadwal">
				<div class="timetable">
					{#if scope === "school"}
						{#each tables as groups, i (i)}
							{#if i > 0}<div class="page-break"></div>{/if}
							{@render head(tables.length > 1 ? `Jadwal pelajaran, bagian ${i + 1} dari ${tables.length}` : "Jadwal pelajaran")}
							<SchoolTable {board} {groups} {style} />
						{/each}
						{@render outside(outsideText(board, board.entries))}
						{#if style === "codes"}
							{@render list("Kode mata pelajaran", codes.subjects)}
							{@render list("Kode guru", codes.teachers)}
						{/if}
					{:else}
						{@const by = scope}
						{#each pages as sheet, i (sheet.id)}
							{#if i > 0}<div class="page-break"></div>{/if}
							{@render head(`Jadwal ${by === "class" ? "kelas" : "mengajar"} ${sheet.title}`)}
							<WeekTable {board} entries={sheet.entries} {by} />
							{@render outside(outsideText(board, sheet.entries))}
						{/each}
					{/if}
				</div>
			</PrintSheet>
		{/if}
	</div>
	{#snippet footer()}
		<Button onclick={onClose}>Tutup</Button>
		{#if !empty}<Button variant="primary" icon="printer" onclick={() => window.print()}>Cetak atau simpan PDF</Button>{/if}
	{/snippet}
</Dialog>

<style>
	.title {
		margin-bottom: 2.5mm;
		text-align: center;
	}
	h1 {
		margin: 0;
		font-size: 1.4em;
		font-weight: 700;
	}
	.title p {
		margin: 0;
	}
	.timetable :global(.kop) {
		margin-bottom: 3mm;
	}
	.outside {
		margin-top: 3mm;
		break-inside: avoid;
	}
	.codes {
		margin-top: 4mm;
	}
	h2 {
		margin: 0 0 1mm;
		font-weight: 700;
		break-after: avoid;
	}
	dl {
		margin: 0;
		columns: 58mm;
		column-gap: 0;
		border: 0.2mm solid #64748b;
	}
	dl div {
		display: flex;
		break-inside: avoid;
		border: 0.1mm solid #94a3b8;
	}
	dt {
		flex: none;
		width: 14mm;
		padding: 0.6mm 1mm;
		border-right: 0.1mm solid #94a3b8;
		font-weight: 700;
	}
	dd {
		margin: 0;
		padding: 0.6mm 1mm;
	}
</style>
