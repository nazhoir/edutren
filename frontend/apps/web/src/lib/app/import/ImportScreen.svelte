<script lang="ts">
// Import from a spreadsheet in three steps on one page: download the template, choose the filled
// file (checked at once), then store the rows that are correct. Nothing is stored before the
// last step, and rows with problems can be downloaded again with the reason next to them.

import { session } from "#lib";
import { beforeNavigate, goto } from "$app/navigation";
import { dateId, num } from "../../shared/core/format";
import { moduleByCode, type ViewConfig } from "../../modules/index";
import { controlClass } from "../../shared/ui/form/control";
import {
	Banner,
	Button,
	confirmDialog,
	EmptyState,
	PageHeader,
	Progress,
	stackTable,
} from "../../shared/ui/index";
import { liveViewLabel } from "../shell/liveNav";
import { invalidateRelationLabels } from "../data/relationLabels.svelte";
import { viewHref } from "../viewSlugs";
import { importBlocked } from "./access";
import type { ReferenceList } from "./references";
import {
	checkOnServer,
	type ImportOutcome,
	loadReferences,
	storeRows,
} from "./run";
import { type ImportRow, importPlan, MAX_ROWS, parseSheet } from "./sheet";
import { cellText, fromSerial } from "./values";

interface Props {
	code: string;
	view: ViewConfig;
}
const { code, view }: Props = $props();

const MAX_FILE_BYTES = 10 * 1024 * 1024;
const SHOWN = 100;
const PREVIEW = 5;

const category = $derived(session.activeContext?.institution_category ?? null);
const mod = $derived(moduleByCode(code));
const label = $derived(liveViewLabel(view, category));
const blocked = $derived(importBlocked(session, code, view));
const plan = $derived(blocked ? null : importPlan(view, category));
const listHref = $derived(
	view.hidden ? `/modules/${code}` : viewHref(code, view.key),
);
const related = $derived(
	(plan?.spec.related ?? []).flatMap((table) => {
		const target = mod?.views.find((v) => v.table === table && !v.custom);
		return target && importBlocked(session, code, target) === null
			? [target]
			: [];
	}),
);
const requiredLabels = $derived(
	(plan?.columns ?? []).filter((c) => c.required).map((c) => c.label),
);

let busy = $state<"template" | "check" | "store" | null>(null);
let progress = $state({ done: 0, total: 0 });
let error = $state<string | null>(null);
let fileName = $state("");
let ignored = $state<string[]>([]);
let rows = $state.raw<ImportRow[]>([]);
let references = $state.raw<ReferenceList[]>([]);
let outcome = $state.raw<ImportOutcome | null>(null);

const good = $derived(rows.filter((row) => !row.issues.length));
const bad = $derived(rows.filter((row) => row.issues.length));
const problems = $derived(references.filter((list) => list.problem));

let leaving = false;
beforeNavigate((navigation) => {
	if (busy !== "store" || leaving) return;
	navigation.cancel();
	const target = navigation.to?.url;
	// Closing the tab shows the browser's own question; there is nowhere to go to afterwards.
	if (!target || navigation.willUnload) return;
	void confirmDialog({
		title: "Tinggalkan halaman ini?",
		message:
			"Penyimpanan masih berjalan. Baris yang belum tersimpan tidak akan masuk.",
		confirmLabel: "Tinggalkan",
		cancelLabel: "Tunggu selesai",
	}).then((leave) => {
		if (!leave) return;
		leaving = true;
		void goto(target);
	});
});

function reset() {
	rows = [];
	ignored = [];
	outcome = null;
	error = null;
}

function save(bytes: Uint8Array, name: string) {
	const url = URL.createObjectURL(
		new Blob([bytes as BlobPart], {
			type: "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
		}),
	);
	const link = document.createElement("a");
	link.href = url;
	link.download = name;
	link.click();
	setTimeout(() => URL.revokeObjectURL(url), 1000);
}

const slug = $derived(
	label
		.toLowerCase()
		.replace(/[^a-z0-9]+/g, "-")
		.replace(/^-|-$/g, ""),
);

async function download(correction?: ImportRow[]) {
	if (!plan || busy) return;
	busy = "template";
	error = null;
	try {
		if (!correction) references = await loadReferences(session, plan);
		const { buildTemplate } = await import("./template");
		save(
			buildTemplate(plan, {
				title: label,
				workspace: session.activeContext?.workspace_name ?? "",
				references,
				rows: correction,
			}),
			correction ? `perbaikan-${slug}.xlsx` : `templat-${slug}.xlsx`,
		);
	} catch (e) {
		error = e instanceof Error ? e.message : "Templat gagal dibuat.";
	} finally {
		busy = null;
	}
}

async function check(event: Event) {
	const input = event.currentTarget as HTMLInputElement;
	const file = input.files?.[0];
	// Lets the same file be chosen again after it is corrected.
	input.value = "";
	if (!file || !plan || busy) return;
	reset();
	fileName = file.name;
	if (file.size > MAX_FILE_BYTES) {
		error = "Ukuran berkas melebihi 10 MB. Bagi datanya ke beberapa berkas.";
		return;
	}
	busy = "check";
	progress = { done: 0, total: 0 };
	try {
		const { readCsv, readWorkbook } = await import("./xlsx");
		const workbook = /\.csv$/i.test(file.name)
			? readCsv(await file.text())
			: readWorkbook(new Uint8Array(await file.arrayBuffer()));
		references = await loadReferences(session, plan);
		const parsed = parseSheet(plan, workbook, references);
		progress = {
			done: 0,
			total: parsed.rows.filter((r) => !r.issues.length).length,
		};
		await checkOnServer(session, plan, parsed.rows, (done) => {
			progress = { ...progress, done };
		});
		ignored = parsed.ignored;
		rows = parsed.rows;
	} catch (e) {
		error = e instanceof Error ? e.message : "Berkas gagal diperiksa.";
	} finally {
		busy = null;
	}
}

async function store(selection: ImportRow[]) {
	if (!plan || busy) return;
	busy = "store";
	error = null;
	const before = outcome;
	progress = { done: 0, total: selection.length };
	try {
		const result = await storeRows(session, plan, selection, (done) => {
			progress = { ...progress, done };
		});
		outcome = {
			...result,
			stored: [...(before?.stored ?? []), ...result.stored],
			pending: [...(before?.pending ?? []), ...result.pending],
			failed: [...(before?.failed ?? []), ...result.failed],
		};
		rows = [...rows];
		invalidateRelationLabels();
	} catch (e) {
		error = e instanceof Error ? e.message : "Data gagal disimpan.";
	} finally {
		busy = null;
	}
}

function previewText(row: ImportRow, index: number): string {
	const cell = row.cells[index];
	const kind = plan?.columns[index]?.kind;
	if (kind === "date" && cell) {
		const iso = row.body[plan?.columns[index]?.name ?? ""];
		// The month is spelled out so a swapped day and month is easy to notice.
		if (typeof iso === "string") return dateId(iso, "long");
		if (typeof cell.value === "number") return fromSerial(cell.value).date;
	}
	return cellText(cell) || "-";
}
</script>

<svelte:head><title>Impor {label} · Edutren</title></svelte:head>

<PageHeader
	title={`Impor ${label.toLowerCase()} dari Excel`}
	description="Tambahkan banyak data sekaligus dari satu berkas. Data yang sudah ada tidak diubah."
	crumbs={[
		{ label: mod?.label ?? code, href: `/modules/${code}` },
		{ label, href: listHref },
		{ label: "Impor" },
	]}
>
	{#snippet actions()}
		{#each related as target (target.key)}
			<Button href={`${viewHref(code, target.key)}/import`} icon="upload">
				Impor {liveViewLabel(target, category).toLowerCase()}
			</Button>
		{/each}
		<Button href={listHref} icon="arrow-left">Kembali</Button>
	{/snippet}
</PageHeader>

{#if !plan}
	<EmptyState icon="lock" title="Impor tidak tersedia" description={blocked ?? "Data ini belum bisa diimpor dari Excel."} />
{:else}
	<div class="grid gap-5">
		<section class="rounded-lg border border-slate-200 bg-white p-4" aria-labelledby="import-template">
			<h2 id="import-template" class="font-semibold text-slate-900">1. Isi templat</h2>
			<p class="mt-1 max-w-3xl text-sm text-slate-600">
				Templat berisi panduan tiap kolom, tabel untuk diisi, dan daftar data yang bisa dipilih. Unduh ulang bila data rujukan seperti kelas atau pegawai baru saja bertambah.
			</p>
			<p class="mt-2 text-sm text-slate-700">
				<span class="font-medium">Wajib diisi:</span> {requiredLabels.join(", ")}.
			</p>
			{#if plan.spec.notes?.length}
				<ul class="mt-2 grid max-w-3xl list-disc gap-1 pl-5 text-sm text-slate-600">
					{#each plan.spec.notes as note (note)}<li>{note}</li>{/each}
				</ul>
			{/if}
			<div class="mt-3">
				<Button
					variant={rows.length ? "secondary" : "primary"}
					icon="download"
					loading={busy === "template"}
					disabled={busy !== null}
					onclick={() => void download()}
				>
					Unduh templat Excel
				</Button>
			</div>
		</section>

		<section class="rounded-lg border border-slate-200 bg-white p-4" aria-labelledby="import-file">
			<h2 id="import-file" class="font-semibold text-slate-900">2. Unggah dan periksa</h2>
			<label for="import-input" class="mt-1 mb-2 block text-sm text-slate-600">
				Pilih berkas .xlsx atau .csv, maksimal {num(MAX_ROWS)} baris. Berkas langsung diperiksa dan belum disimpan.
			</label>
			<input
				id="import-input"
				type="file"
				accept=".xlsx,.csv"
				class="{controlClass} max-w-xl cursor-pointer py-2 disabled:cursor-not-allowed"
				disabled={busy !== null}
				onchange={(event) => void check(event)}
			/>
			{#if fileName}<p class="mt-2 text-sm text-slate-600">Berkas: <span class="break-all">{fileName}</span></p>{/if}
			{#if busy === "check"}
				<div class="mt-3 max-w-xl" role="status">
					<Progress value={progress.done} max={progress.total || 1} label="Memeriksa isi berkas" />
				</div>
			{/if}
		</section>

		{#if error}<Banner tone="danger" title="Belum berhasil">{error}</Banner>{/if}

		{#if problems.length}
			<Banner tone="warning" title="Sebagian daftar rujukan tidak lengkap">
				<ul class="grid gap-0.5">
					{#each problems as list (list.table)}<li>{list.title}: {list.problem}</li>{/each}
				</ul>
			</Banner>
		{/if}

		{#if rows.length}
			<section class="rounded-lg border border-slate-200 bg-white p-4" aria-labelledby="import-result">
				<h2 id="import-result" class="font-semibold text-slate-900">3. Simpan</h2>

				{#if busy === "store"}
					<div class="mt-3 max-w-xl" role="status">
						<Progress value={progress.done} max={progress.total || 1} label={`Menyimpan ${num(progress.done)} dari ${num(progress.total)} baris`} />
						<p class="mt-2 text-sm text-slate-600">Jangan menutup halaman ini.</p>
					</div>
				{:else if outcome}
					<div class="mt-2 grid gap-3">
						{#if outcome.stored.length}
							<Banner tone="success" title={`${num(outcome.stored.length)} baris tersimpan`} />
						{/if}
						{#if outcome.pending.length}
							<Banner tone="info" title={`${num(outcome.pending.length)} baris menunggu persetujuan`}>
								Data ini tersimpan setelah disetujui di menu Persetujuan.
							</Banner>
						{/if}
						{#if outcome.stopped || outcome.unsent.length}
							<Banner tone="warning" title={`${num(outcome.unsent.length)} baris belum terkirim`}>
								{outcome.stopped ?? "Penyimpanan berhenti."} Melanjutkan tidak akan menggandakan baris yang sudah tersimpan.
							</Banner>
						{/if}
						<div class="flex flex-wrap gap-2">
							{#if outcome.unsent.length}
								<Button variant="primary" icon="refresh" onclick={() => void store(outcome?.unsent ?? [])}>
									Lanjutkan menyimpan
								</Button>
							{/if}
							<Button href={listHref} icon="list">Lihat {label.toLowerCase()}</Button>
						</div>
					</div>
				{:else}
					<p class="mt-1 text-sm text-slate-700" role="status">
						{num(rows.length)} baris dibaca: <strong>{num(good.length)} siap disimpan</strong>{#if bad.length}, <strong class="text-rose-700">{num(bad.length)} perlu diperbaiki</strong>{/if}.
					</p>
					<div class="mt-3 flex flex-wrap gap-2">
						{#if good.length}
							<Button variant="primary" icon="check" disabled={busy !== null} onclick={() => void store(good)}>
								Simpan {num(good.length)} baris{bad.length ? " yang benar" : ""}
							</Button>
						{/if}
					</div>
				{/if}

				{#if ignored.length}
					<p class="mt-3 text-sm text-slate-600">Kolom yang tidak dikenal dan dilewati: {ignored.join(", ")}.</p>
				{/if}
			</section>

			{#if bad.length && busy !== "store"}
				<section class="rounded-lg border border-rose-200 bg-white p-4" aria-labelledby="import-issues">
					<div class="flex flex-wrap items-start justify-between gap-3">
						<div>
							<h2 id="import-issues" class="font-semibold text-slate-900">{num(bad.length)} baris perlu diperbaiki</h2>
							<p class="mt-1 max-w-2xl text-sm text-slate-600">
								Unduh baris ini saja, perbaiki sesuai kolom keterangan, lalu unggah lagi. Atau perbaiki berkas asli dan unggah ulang.
							</p>
						</div>
						<Button icon="download" loading={busy === "template"} disabled={busy !== null} onclick={() => void download(bad)}>
							Unduh baris bermasalah
						</Button>
					</div>
					<!-- svelte-ignore a11y_no_noninteractive_tabindex (keyboard users scroll this box) -->
					<div class="mt-3 max-h-96 overflow-auto rounded-md border border-slate-200" role="region" aria-label="Daftar masalah" tabindex="0">
						<table {@attach stackTable} class="min-w-full text-left text-sm">
							<thead class="sticky top-0 bg-slate-50 text-slate-700">
								<tr><th scope="col" class="px-3 py-2">Baris</th><th scope="col" class="px-3 py-2">Kolom</th><th scope="col" class="px-3 py-2">Masalah</th></tr>
							</thead>
							<tbody>
								{#each bad.slice(0, SHOWN) as row (row.key)}
									{#each row.issues as issue, i (i)}
										<tr class="border-t border-slate-100 align-top">
											<td class="px-3 py-2 tabular-nums">{row.line}</td>
											<td class="px-3 py-2 text-slate-700">{issue.column || "Seluruh baris"}</td>
											<td class="px-3 py-2 text-slate-900">{issue.message}</td>
										</tr>
									{/each}
								{/each}
							</tbody>
						</table>
					</div>
					{#if bad.length > SHOWN}
						<p class="mt-2 text-sm text-slate-600">Menampilkan {SHOWN} baris pertama. Daftar lengkap ada di berkas unduhan.</p>
					{/if}
				</section>
			{/if}

			{#if good.length && !outcome && busy !== "store"}
				<section class="rounded-lg border border-slate-200 bg-white p-4" aria-labelledby="import-preview">
					<h2 id="import-preview" class="font-semibold text-slate-900">Contoh yang akan disimpan</h2>
					<!-- svelte-ignore a11y_no_noninteractive_tabindex (keyboard users scroll this box) -->
					<div class="mt-3 overflow-x-auto rounded-md border border-slate-200" role="region" aria-label="Contoh data" tabindex="0">
						<table class="min-w-full text-left text-sm">
							<thead class="bg-slate-50 text-slate-700">
								<tr>
									<th scope="col" class="px-3 py-2">Baris</th>
									{#each plan.columns as column (column.name)}<th scope="col" class="px-3 py-2 whitespace-nowrap">{column.label}</th>{/each}
								</tr>
							</thead>
							<tbody>
								{#each good.slice(0, PREVIEW) as row (row.key)}
									<tr class="border-t border-slate-100">
										<td class="px-3 py-2 tabular-nums">{row.line}</td>
										{#each plan.columns as column, i (column.name)}
											<td class="max-w-64 truncate px-3 py-2 whitespace-nowrap">{previewText(row, i)}</td>
										{/each}
									</tr>
								{/each}
							</tbody>
						</table>
					</div>
				</section>
			{/if}
		{/if}
	</div>
{/if}
