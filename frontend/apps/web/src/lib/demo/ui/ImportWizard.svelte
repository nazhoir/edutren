<script lang="ts">
	// Impor CSV: unduh templat → unggah → pratinjau + validasi (dry-run) → impor → laporan.
	import { download, importRows, type ImportReport } from "../data/api";
	import { formFields } from "../modules/fields";
	import type { ViewConfig } from "../modules/types";
	import { perform } from "../state/query.svelte";
	import Banner from "./Banner.svelte";
	import Button from "./Button.svelte";
	import Dialog from "./Dialog.svelte";
	import Icon from "./Icon.svelte";

	interface Props {
		open: boolean;
		view: ViewConfig;
		onClose: () => void;
	}

	const { open, view, onClose }: Props = $props();
	type Step = "upload" | "preview" | "done";
	let step = $state<Step>("upload");
	let fileLabel = $state("");
	let records = $state<Record<string, string>[]>([]);
	let report = $state<ImportReport | null>(null);
	let busy = $state(false);
	const columns = $derived(formFields(view, "create").flatMap((s) => s.fields).filter((f) => f.kind !== "file" && f.kind !== "json"));

	function reset() {
		step = "upload";
		fileLabel = "";
		records = [];
		report = null;
	}

	function template() {
		const header = columns.map((c) => c.name).join(",");
		const example = columns.map((c) => (c.name === "nik" ? "3273010101100001" : c.kind === "date" ? "2026-07-15" : c.kind === "money" ? "75000000" : c.options?.[0]?.value ?? "")).join(",");
		download(`templat-${view.key}.csv`, `﻿${header}\n${example}\n`);
	}

	function parse(text: string): Record<string, string>[] {
		const lines = text.replace(/^﻿/, "").split(/\r?\n/).filter((l) => l.trim());
		const head = (lines[0] ?? "").split(/[,;]/).map((h) => h.trim());
		return lines.slice(1).map((line) => {
			const cells = line.split(/[,;]/);
			return Object.fromEntries(head.map((h, i) => [h, (cells[i] ?? "").trim()]));
		});
	}

	async function pick(event: Event) {
		const file = (event.currentTarget as HTMLInputElement).files?.[0];
		if (!file) return;
		fileLabel = file.name;
		records = parse(await file.text());
		await validate();
	}

	function useSample() {
		fileLabel = `contoh-${view.key}.csv`;
		const sample: Record<string, string>[] = [];
		for (let i = 0; i < 6; i++) {
			const row: Record<string, string> = {};
			for (const c of columns) {
				if (c.name === "nik") row[c.name] = i === 2 ? "12345" : `32730101011000${String(10 + i).padStart(2, "0")}`;
				else if (c.kind === "date") row[c.name] = "2026-07-15";
				else if (c.kind === "money" || c.kind === "number" || c.kind === "decimal") row[c.name] = i === 4 ? "abc" : "100";
				else if (c.options?.length) row[c.name] = c.options[i % c.options.length]?.value ?? "";
				else if (c.kind === "entity" || c.kind === "person") row[c.name] = "";
				else row[c.name] = i === 3 && c.required ? "" : `Contoh ${c.label} ${i + 1}`;
			}
			sample.push(row);
		}
		records = sample;
		void validate();
	}

	async function validate() {
		busy = true;
		const res = await perform(() => importRows(view, records, true), { silentError: false });
		busy = false;
		if (res.ok) {
			report = res.value;
			step = "preview";
		}
	}

	async function commit() {
		busy = true;
		const res = await perform(() => importRows(view, records, false), { success: (r) => `${r.created} data diimpor${r.queued ? `, ${r.queued} menunggu persetujuan` : ""}.` });
		busy = false;
		if (res.ok) {
			report = res.value;
			step = "done";
		}
	}
</script>

<Dialog {open} title="Impor {view.label.toLowerCase()}" description="CSV/XLSX maksimal 5.000 baris; validasi dijalankan dulu tanpa menyimpan (dry-run)." size="lg" onClose={() => { reset(); onClose(); }}>
	<ol class="mb-4 flex gap-2 text-xs" aria-label="Langkah impor">
		{#each [["upload", "1. Unggah"], ["preview", "2. Validasi"], ["done", "3. Selesai"]] as [key, label]}
			<li class="rounded-full px-2.5 py-1 {step === key ? 'bg-teal-700 text-white' : 'bg-slate-100 text-slate-600'}" aria-current={step === key ? "step" : undefined}>{label}</li>
		{/each}
	</ol>
	{#if step === "upload"}
		<div class="space-y-4">
			<Banner tone="info" title="Kunci alami">
				Baris dengan {view.table.includes("student") || view.table.includes("employee") ? "NIK" : "kode"} yang sudah ada dianggap duplikat dan ditolak. Kolom wajib: {columns.filter((c) => c.required).map((c) => c.label).join(", ") || "—"}.
			</Banner>
			<div class="flex flex-wrap gap-2">
				<Button icon="download" onclick={template}>Unduh templat CSV</Button>
				<Button variant="subtle" icon="sparkles" onclick={useSample}>Pakai berkas contoh (ada galat)</Button>
			</div>
			<label class="flex cursor-pointer flex-col items-center gap-2 rounded-lg border-2 border-dashed border-slate-300 bg-slate-50 px-4 py-10 text-center hover:border-teal-400">
				<Icon name="upload" size={26} class="text-slate-500" />
				<span class="text-sm font-medium text-slate-800">Pilih berkas CSV</span>
				<span class="text-xs text-slate-500">atau seret ke sini · pemisah koma atau titik koma</span>
				<input type="file" accept=".csv,text/csv" class="sr-only" onchange={pick} />
			</label>
			{#if busy}<p class="text-sm text-slate-600">Memvalidasi {records.length} baris…</p>{/if}
		</div>
	{:else if report}
		<div class="space-y-4">
			<p class="text-sm text-slate-700">Berkas <strong>{fileLabel}</strong> · {report.total} baris.</p>
			<div class="grid gap-3 sm:grid-cols-3">
				<div class="rounded-lg border border-slate-200 p-3"><p class="text-xs text-slate-500">Total</p><p class="text-xl font-semibold">{report.total}</p></div>
				<div class="rounded-lg border border-emerald-200 bg-emerald-50 p-3"><p class="text-xs text-emerald-800">Valid</p><p class="text-xl font-semibold text-emerald-900">{report.valid}</p></div>
				<div class="rounded-lg border border-rose-200 bg-rose-50 p-3"><p class="text-xs text-rose-800">Galat</p><p class="text-xl font-semibold text-rose-900">{report.errors.length}</p></div>
			</div>
			{#if step === "done"}
				<Banner tone="success" title="Impor selesai">{report.created} data dibuat{report.queued ? `, ${report.queued} menunggu persetujuan berjenjang` : ""}. Baris bergalat tidak disimpan; perbaiki lalu impor ulang.</Banner>
			{/if}
			{#if report.errors.length}
				<div class="max-h-64 overflow-auto rounded-md border border-slate-200">
					<table class="w-full text-sm">
						<thead class="sticky top-0 bg-slate-50 text-left text-xs text-slate-600"><tr><th class="px-3 py-2">Baris</th><th class="px-3 py-2">Kolom</th><th class="px-3 py-2">Pesan</th></tr></thead>
						<tbody>
							{#each report.errors as e}<tr class="border-t border-slate-100"><td class="px-3 py-2 tabular-nums">{e.row}</td><td class="px-3 py-2 font-mono text-xs">{e.field}</td><td class="px-3 py-2 text-rose-700">{e.message}</td></tr>{/each}
						</tbody>
					</table>
				</div>
			{/if}
		</div>
	{/if}
	{#snippet footer()}
		{#if step === "preview"}
			<Button onclick={reset}>Ganti berkas</Button>
			<Button variant="primary" icon="upload" loading={busy} reason={report && report.valid === 0 ? "Tidak ada baris valid." : null} onclick={commit}>Impor {report?.valid ?? 0} baris valid</Button>
		{:else}
			<Button onclick={() => { reset(); onClose(); }}>{step === "done" ? "Tutup" : "Batal"}</Button>
		{/if}
	{/snippet}
</Dialog>
