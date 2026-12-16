<script lang="ts">
	import type { FieldDef, Row } from "../core/types";
	import { dateId, dateTimeId, maskNik, rupiah } from "../core/format";
	import { enumLabel } from "../core/labels";
	import { download, toCsv } from "../data/api";
	import { holderName, refLabel } from "../data/titles";
	import { demo } from "../state/demo.svelte";
	import Banner from "./Banner.svelte";
	import Button from "./Button.svelte";
	import Dialog from "./Dialog.svelte";

	interface Props {
		open: boolean;
		title: string;
		filename: string;
		columns: FieldDef[];
		rows: Row[];
		selectedCount?: number;
		onClose: () => void;
	}

	const { open, title, filename, columns, rows, selectedCount = 0, onClose }: Props = $props();
	let format = $state<"csv" | "xlsx" | "pdf">("csv");
	let scope = $state<"filtered" | "selected">("filtered");
	let maskSensitive = $state(true);
	let busy = $state(false);
	let progress = $state(0);
	const large = $derived(rows.length > 10_000);

	function cell(row: Row, name: string): string {
		const field = columns.find((c) => c.name === name);
		const v = row[name];
		if (v === null || v === undefined) return "";
		if (name === "nik") return maskSensitive ? maskNik(v) : String(v);
		if (name === "person_id") return holderName(v, row.person_type);
		if (field?.ref) return refLabel(field.ref, v);
		if (field?.kind === "money") return rupiah(v);
		if (field?.column?.kind === "date") return dateId(v);
		if (field?.column?.kind === "datetime") return dateTimeId(v);
		if (field?.column?.kind === "enum") return enumLabel(v);
		if (typeof v === "object") return JSON.stringify(v);
		return String(v);
	}

	async function run() {
		busy = true;
		progress = 0;
		for (let i = 1; i <= 5; i++) {
			await new Promise((r) => setTimeout(r, 120));
			progress = i * 20;
		}
		busy = false;
		if (format === "csv" || format === "xlsx") {
			download(`${filename}.csv`, toCsv(columns, rows, cell));
			demo.toast(format === "xlsx" ? "Berkas diunduh (XLSX disimulasikan sebagai CSV)" : "CSV diunduh", "success", `${rows.length} baris`);
		} else {
			demo.toast("PDF disiapkan", "info", "Membuka pratinjau cetak peramban.");
			window.print();
		}
		onClose();
	}
</script>

<Dialog {open} title="Ekspor {title.toLowerCase()}" description="Kolom mengikuti tampilan daftar; filter dan pencarian yang aktif ikut diterapkan." size="md" {onClose}>
	<div class="space-y-4">
		<fieldset>
			<legend class="mb-1.5 text-sm font-medium text-slate-800">Format</legend>
			<div class="flex flex-wrap gap-2">
				{#each [["csv", "CSV"], ["xlsx", "Excel (XLSX)"], ["pdf", "PDF"]] as [value, label]}
					<label class="flex min-h-11 cursor-pointer items-center gap-2 rounded-md border px-3 text-sm {format === value ? 'border-teal-600 bg-teal-50' : 'border-slate-300'}"><input type="radio" name="fmt" {value} checked={format === value} onchange={() => (format = value as "csv")} class="accent-teal-700" />{label}</label>
				{/each}
			</div>
		</fieldset>
		<fieldset>
			<legend class="mb-1.5 text-sm font-medium text-slate-800">Data</legend>
			<div class="flex flex-wrap gap-2">
				<label class="flex min-h-11 cursor-pointer items-center gap-2 rounded-md border px-3 text-sm {scope === 'filtered' ? 'border-teal-600 bg-teal-50' : 'border-slate-300'}"><input type="radio" name="scope" checked={scope === "filtered"} onchange={() => (scope = "filtered")} class="accent-teal-700" />Semua hasil filter ({rows.length})</label>
				<label class="flex min-h-11 items-center gap-2 rounded-md border px-3 text-sm {selectedCount ? 'cursor-pointer' : 'cursor-not-allowed opacity-60'} {scope === 'selected' ? 'border-teal-600 bg-teal-50' : 'border-slate-300'}"><input type="radio" name="scope" disabled={!selectedCount} checked={scope === "selected"} onchange={() => (scope = "selected")} class="accent-teal-700" />Terpilih ({selectedCount})</label>
			</div>
		</fieldset>
		<label class="flex items-center gap-2 text-sm"><input type="checkbox" bind:checked={maskSensitive} class="size-4 accent-teal-700" />Masker NIK dan data sensitif</label>
		{#if large}<Banner tone="info">Lebih dari 10.000 baris: ekspor diproses di latar belakang dan tautan unduhan dikirim ke notifikasi.</Banner>{/if}
		{#if busy}
			<div><p class="text-sm text-slate-700">Menyiapkan berkas… {progress}%</p><div class="mt-1 h-2 rounded bg-slate-100"><div class="h-full rounded bg-teal-600" style="width: {progress}%"></div></div></div>
		{/if}
	</div>
	{#snippet footer()}
		<Button onclick={onClose} disabled={busy}>Batal</Button>
		<Button variant="primary" icon="download" loading={busy} onclick={run} reason={rows.length === 0 ? "Tidak ada data untuk diekspor." : null}>Ekspor</Button>
	{/snippet}
</Dialog>
