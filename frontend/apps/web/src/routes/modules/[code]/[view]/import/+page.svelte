<script lang="ts">
// Employee CSV import (K-66 Stage 7): a dry validation first, then save
// only when there are no errors. The `/employees/import` endpoint rejects the whole
// batch when one row is invalid, so this page shows errors per row.
import { page } from "$app/state";
import { session } from "#lib";
import { moduleByCode, viewOf } from "../../../../../lib/shared/modules/registry";
import { viewHref } from "../../../../../lib/app/viewSlugs";
import Banner from "../../../../../lib/shared/ui/Banner.svelte";
import Button from "../../../../../lib/shared/ui/Button.svelte";
import PageHeader from "../../../../../lib/shared/ui/PageHeader.svelte";
import { controlClass, controlMonoClass } from "../../../../../lib/shared/ui/form/control";

type ImportIssue = { line: number; field: string; message: string };
type ImportPreviewRow = {
	line: number;
	nik_masked: string;
	full_name: string;
	employee_class: string | null;
	workforce_category: string | null;
	employment_status: string | null;
};
type ImportResult = {
	dry_run: boolean;
	total_rows: number;
	valid_rows: number;
	inserted_rows: number;
	skipped_duplicates: number;
	issues: ImportIssue[];
	preview: ImportPreviewRow[];
};

const code = $derived(page.params.code ?? "");
const viewKey = $derived(
	viewOf(code, page.params.view ?? "")?.key ?? page.params.view ?? "",
);
const view = $derived(viewOf(code, viewKey));
const backHref = $derived(view ? viewHref(code, view.key) : `/modules/${code}`);

const EXAMPLE = `nik,full_name,birth_date,gender,birth_place,employee_class,workforce_category,employment_status
3512150312010005,Ahmad Contoh,1990-01-02,L,Situbondo,SATUAN_PENDIDIKAN,PENDIDIK,GTY`;

let csv = $state(EXAMPLE);
let result = $state<ImportResult | null>(null);
let dryRun = $state(true);
let busy = $state(false);
let error = $state<string | null>(null);
let notice = $state<string | null>(null);

async function submit(tryOnly: boolean) {
	error = null;
	notice = null;
	busy = true;
	dryRun = tryOnly;
	try {
		const res = await session.client.apiWrite<ImportResult>(
			"/api/v1/employees/import?dry_run=" + (tryOnly ? "true" : "false"),
			{ method: "POST", body: JSON.stringify({ csv }) },
		);
		result = res.data;
		if (!tryOnly && res.data.inserted_rows > 0) {
			notice = `${res.data.inserted_rows} pegawai diimpor dengan status "Perlu ditinjau".`;
		}
	} catch (err) {
		error = err instanceof Error ? err.message : "Impor gagal.";
	} finally {
		busy = false;
	}
}
</script>

<PageHeader
	title="Impor pegawai"
	description="Tempel CSV atau pilih berkas. Baris pertama berisi nama kolom."
	crumbs={[
		{ label: code ? (moduleByCode(code)?.label ?? code) : "Modul", href: `/modules/${code}` },
		{ label: view?.label ?? "Daftar", href: backHref },
		{ label: "Impor" },
	]}
>
	{#snippet actions()}
		<Button href={backHref} variant="secondary" icon="arrow-left">Kembali</Button>
	{/snippet}
</PageHeader>

{#if code !== "employees"}
	<Banner tone="warning" title="Impor belum tersedia">
		Halaman impor CSV saat ini hanya untuk modul Pegawai (GTK). Modul lain
		belum menyediakan endpoint impor.
	</Banner>
{:else}
	<div class="grid gap-4 lg:grid-cols-[2fr_1fr]">
		<section class="rounded-lg border border-slate-200 bg-white p-4">
			<label class="mb-3 block text-sm">
				<span class="mb-1 block font-medium text-slate-800">Berkas CSV (opsional)</span>
				<input
					class={controlClass}
					type="file"
					accept=".csv,text/csv"
					onchange={(event) => {
						const file = event.currentTarget.files?.[0];
						if (!file) return;
						void file.text().then((text) => {
							csv = text;
							result = null;
							notice = null;
						});
					}}
				/>
			</label>
			<label class="block text-sm">
				<span class="mb-1 block font-medium text-slate-800">Isi CSV</span>
				<textarea
					class="{controlMonoClass} min-h-64 py-2"
					bind:value={csv}
					oninput={() => {
						result = null;
						notice = null;
					}}
					spellcheck="false"
				></textarea>
			</label>
			<p class="mt-2 text-xs text-slate-500">
				Kolom wajib: <code>nik, full_name, birth_date, gender</code>. Kolom opsional:
				<code
					>birth_place, employee_class, workforce_category, employment_status,
					functional_role, started_on, appointed_on, satminkal_name, phone,
					email</code
				>.
			</p>
			<div class="mt-3 flex flex-wrap gap-2">
				<Button
					variant="secondary"
					icon="check"
					disabled={busy}
					onclick={() => void submit(true)}
				>
					Periksa (dry-run)
				</Button>
				<Button
					variant="primary"
					icon="upload"
					disabled={busy || !result || result.issues.length > 0 || result.valid_rows === 0}
					onclick={() => void submit(false)}
				>
					Impor sekarang
				</Button>
			</div>
		</section>

		<section class="grid content-start gap-3">
			{#if error}
				<Banner tone="danger" title="Impor gagal">{error}</Banner>
			{/if}
			{#if notice}
				<Banner tone="success" title="Berhasil">{notice}</Banner>
			{/if}
			{#if result}
				<div class="rounded-lg border border-slate-200 bg-white p-4 text-sm">
					<p class="font-medium text-slate-800">
						{result.dry_run ? "Hasil pemeriksaan" : "Hasil impor"}
					</p>
					<dl class="mt-3 grid grid-cols-2 gap-2">
						<dt class="text-slate-500">Total baris</dt>
						<dd class="text-right font-medium">{result.total_rows}</dd>
						<dt class="text-slate-500">Baris sah</dt>
						<dd class="text-right font-medium">{result.valid_rows}</dd>
						<dt class="text-slate-500">Tersimpan</dt>
						<dd class="text-right font-medium">{result.inserted_rows}</dd>
						<dt class="text-slate-500">Galat</dt>
						<dd class="text-right font-medium">{result.issues.length}</dd>
					</dl>
				</div>
				{#if result.issues.length}
					<div class="rounded-lg border border-rose-200 bg-white p-4 text-sm">
						<p class="font-medium text-rose-700">Galat per baris</p>
						<ul class="mt-2 grid gap-1">
							{#each result.issues as issue}
								<li>Baris {issue.line}: {issue.field} — {issue.message}</li>
							{/each}
						</ul>
					</div>
				{/if}
				{#if result.preview.length}
					<div class="overflow-x-auto rounded-lg border border-slate-200 bg-white">
						<table class="min-w-full text-sm">
							<thead class="bg-slate-50 text-left text-slate-600">
								<tr>
									<th class="px-3 py-2">Baris</th>
									<th class="px-3 py-2">NIK</th>
									<th class="px-3 py-2">Nama</th>
									<th class="px-3 py-2">Jenis pegawai</th>
								</tr>
							</thead>
							<tbody>
								{#each result.preview as row}
									<tr class="border-t border-slate-100">
										<td class="px-3 py-2">{row.line}</td>
										<td class="px-3 py-2 font-mono">{row.nik_masked}</td>
										<td class="px-3 py-2">{row.full_name}</td>
										<td class="px-3 py-2">{row.employee_class ?? "—"}</td>
									</tr>
								{/each}
							</tbody>
						</table>
					</div>
				{/if}
			{/if}
		</section>
	</div>
{/if}
