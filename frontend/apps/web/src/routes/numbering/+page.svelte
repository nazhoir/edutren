<script lang="ts">
import {
	controlClass,
	controlMonoClass,
} from "../../lib/shared/ui/form/control";
// Registration numbers & numbering (K-51): one format source `core_number_formats`,
// formats per (subject, document type); a saved pattern changes the next number.

import { onMount } from "svelte";
import { session } from "#lib";
import { gotoLogin } from "../../lib/app/shell/navigation";
import {
	formatLabel,
	NUMBER_SUBJECTS,
	NUMBER_TOKENS,
	type NumberFormat,
	patternProblem,
	renderNumberPattern,
	subjectProblem,
} from "../../lib/app/settings/numbering";
import { enumLabel } from "../../lib/shared/core/labels";
import Banner from "../../lib/shared/ui/Banner.svelte";
import Button from "../../lib/shared/ui/Button.svelte";
import Dialog from "../../lib/shared/ui/Dialog.svelte";
import EmptyState from "../../lib/shared/ui/EmptyState.svelte";
import PageHeader from "../../lib/shared/ui/PageHeader.svelte";
import StatCard from "../../lib/shared/ui/StatCard.svelte";
import { stackTable } from "../../lib/shared/ui/stackTable";

let items = $state<NumberFormat[]>([]);
let loading = $state(true);
let saving = $state(false);
let error = $state<string | null>(null);
let notice = $state<string | null>(null);

let dialogOpen = $state(false);
let editingId = $state<string | null>(null);
let subject = $state("STUDENT");
let kind = $state("");
let pattern = $state("{TAHUN_MASUK}{SEQ:4}");
let resetPeriod = $state("YEARLY");
let padding = $state(4);
let nextValue = $state(1);
let description = $state("");
let previewText = $state("");
let previewUnitCode = $state("HUMAS");
let previewClassification = $state("UND");
let formError = $state("");

function subjectLabel(code: string): string {
	return NUMBER_SUBJECTS.find((s) => s.code === code)?.label ?? enumLabel(code);
}

async function load() {
	if (!session.hasSession()) {
		await gotoLogin();
		return;
	}
	loading = true;
	error = null;
	try {
		items = await session.client.listNumberFormats();
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal memuat data penomoran.";
	} finally {
		loading = false;
	}
}

function openEdit(item?: NumberFormat) {
	formError = "";
	previewText = "";
	editingId = item?.id ?? null;
	if (item) {
		subject = item.subject;
		kind = item.kind ?? "";
		pattern = item.pattern;
		resetPeriod = item.reset_period;
		padding = item.padding;
		nextValue = item.next_value;
		description = item.description ?? "";
	} else {
		subject = "LETTER";
		kind = "";
		pattern = "{TAHUN}/{BULAN}/{SEQ:5}";
		resetPeriod = "YEARLY";
		padding = 5;
		nextValue = 1;
		description = "";
	}
	dialogOpen = true;
}

async function runPreview() {
	formError = "";
	try {
		const res = await session.client.previewNumberFormat({
			pattern,
			seq: Number(nextValue),
			padding: Number(padding),
			unit_code: previewUnitCode.trim() || undefined,
			classification: previewClassification.trim() || undefined,
		} as Parameters<typeof session.client.previewNumberFormat>[0]);
		previewText = res.preview ?? "";
	} catch (err) {
		formError = err instanceof Error ? err.message : "Gagal membuat pratinjau.";
	}
}

async function save(e: SubmitEvent) {
	e.preventDefault();
	formError = "";
	const problem = subjectProblem(subject, kind) ?? patternProblem(pattern);
	if (problem) {
		formError = problem;
		return;
	}
	if (Number(nextValue) < 1) {
		formError = "Nomor urut berikutnya minimal 1.";
		return;
	}
	if (Number(padding) < 1 || Number(padding) > 10) {
		formError = "Panjang digit harus 1–10.";
		return;
	}
	saving = true;
	error = null;
	notice = null;
	try {
		const payload = {
			subject,
			kind: kind.trim().toUpperCase() || null,
			pattern: pattern.trim(),
			reset_period: resetPeriod,
			padding: Number(padding),
			next_value: Number(nextValue),
			description: description.trim() || null,
		};
		if (editingId) await session.client.updateNumberFormat(editingId, payload);
		else await session.client.createNumberFormat(payload);
		dialogOpen = false;
		notice =
			"Format penomoran disimpan; nomor berikutnya terbit memakai pola baru.";
		await load();
	} catch (err) {
		formError = err instanceof Error ? err.message : "Gagal menyimpan format.";
	} finally {
		saving = false;
	}
}

async function removeFormat(item: NumberFormat) {
	error = null;
	notice = null;
	try {
		await session.client.deleteNumberFormat(item.id);
	} catch (err) {
		error = err instanceof Error ? err.message : "Gagal menghapus format.";
		return;
	}
	notice = `Format ${formatLabel(item, subjectLabel)} dihapus; penerbitan kembali ke pola bawaan.`;
	await load();
}

onMount(() => {
	void load();
});
</script>

<svelte:head>
	<title>Nomor induk &amp; penomoran · Edutren</title>
</svelte:head>

<PageHeader
	title="Nomor induk & penomoran"
	description="Satu tempat untuk semua format nomor. Pola yang disimpan langsung dipakai saat nomor berikutnya terbit; tandai jenis dokumen bila tiap jenis punya pola sendiri."
	icon="hash"
	crumbs={[{ label: "Admin", href: "/" }, { label: "Nomor induk" }]}
>
	{#snippet actions()}
		<Button variant="primary" icon="plus" onclick={() => openEdit()}>Atur format</Button>
	{/snippet}
</PageHeader>

{#if notice}
	<div class="mb-4"><Banner tone="success">{notice}</Banner></div>
{/if}
{#if error}
	<div class="mb-4"><Banner tone="danger">{error}</Banner></div>
{/if}

<div class="mb-5 grid gap-3 sm:grid-cols-3">
	<StatCard
		label="Format terdaftar"
		value={String(items.length)}
		icon="hash"
		tone="accent"
		hint={session.activeContext?.workspace_name ?? "Ruang kerja aktif"}
	/>
	<StatCard
		label="Mulai lagi tiap tahun"
		value={String(items.filter((i) => i.reset_period === "YEARLY").length)}
		icon="calendar"
		tone="info"
		hint="Nomor urut kembali ke 1 tiap tahun"
	/>
	<StatCard
		label="Jenis nomor"
		value={String(NUMBER_SUBJECTS.length)}
		icon="layers"
		tone="neutral"
		hint="NIY, siswa, pegawai, surat, sertifikat, mutasi, faktur, jurnal, POS"
	/>
</div>

<section class="mb-6">
	<h2 class="mb-2 text-sm font-semibold text-slate-900">Format penomoran pada {session.activeContext?.workspace_name ?? "ruang kerja aktif"}</h2>
	{#if loading}
		<p class="py-10 text-center text-sm text-slate-500">Memuat format penomoran…</p>
	{:else if items.length === 0}
		<EmptyState icon="hash" title="Belum ada format penomoran" description="Tanpa format tersimpan, nomor memakai pola bawaan (mis. INV/2026/01/00001). Tambahkan format bila ingin pola sendiri.">
			{#snippet children()}
				<Button variant="primary" icon="plus" onclick={() => openEdit()}>Atur format pertama</Button>
			{/snippet}
		</EmptyState>
	{:else}
		<div class="overflow-x-auto rounded-lg border border-slate-200 bg-white">
			<table {@attach stackTable} class="w-full min-w-[680px] text-sm">
				<thead class="bg-slate-50 text-left text-xs font-semibold text-slate-600 uppercase">
					<tr>
						<th class="px-3 py-2.5">Untuk</th>
						<th class="px-3 py-2.5">Pola</th>
						<th class="px-3 py-2.5">Contoh nomor berikutnya</th>
						<th class="px-3 py-2.5">Reset</th>
						<th class="px-3 py-2.5 text-right"><span class="sr-only">Aksi</span></th>
					</tr>
				</thead>
				<tbody class="divide-y divide-slate-100">
					{#each items as f (f.id)}
						<tr>
							<td class="px-3 py-2.5">
								<span class="font-medium text-slate-900">{formatLabel(f, subjectLabel)}</span>
								{#if f.description}
									<span class="block text-xs text-slate-500">{f.description}</span>
								{/if}
							</td>
							<td class="px-3 py-2.5 font-mono text-xs text-slate-800">{f.pattern}</td>
							<td class="px-3 py-2.5 font-mono text-xs font-semibold text-teal-900">
								{renderNumberPattern(f.pattern, f.next_value, f.padding)}
							</td>
							<td class="px-3 py-2.5 text-xs text-slate-600">{enumLabel(f.reset_period)}</td>
							<td class="px-3 py-2.5 text-right">
								<Button size="sm" variant="ghost" icon="edit" onclick={() => openEdit(f)}>Ubah</Button>
								<Button size="sm" variant="ghost" icon="trash" onclick={() => void removeFormat(f)}>Hapus</Button>
							</td>
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
		<p class="mt-2 text-xs text-slate-500">
			Format per jenis dokumen (mis. <code>LETTER</code> · <code>UNDANGAN</code>) berlaku di atas format
			bawaan subjek. Bila penerbit tidak menyebut jenis, dipakai format bawaan subjek.
		</p>
	{/if}
</section>

<Dialog open={dialogOpen} title={editingId ? "Ubah format penomoran" : "Atur format penomoran"} size="lg" onClose={() => (dialogOpen = false)}>
	{#if formError}
		<div class="mb-3"><Banner tone="danger">{formError}</Banner></div>
	{/if}
	<form id="number-fmt-form" onsubmit={save} class="space-y-4">
		<div class="grid gap-3 sm:grid-cols-2">
			<label class="block text-sm">
				<span class="mb-1 block font-medium text-slate-800">Subjek penomoran</span>
				<select bind:value={subject} disabled={editingId !== null} class={controlClass}>
					{#each NUMBER_SUBJECTS as s (s.code)}
						<option value={s.code}>{s.label}</option>
					{/each}
				</select>
			</label>
			<label class="block text-sm">
				<span class="mb-1 block font-medium text-slate-800">Jenis dokumen (opsional)</span>
				<input
					type="text"
					bind:value={kind}
					disabled={editingId !== null}
					placeholder="mis. UNDANGAN untuk surat"
				 class={controlClass}
				/>
				<span class="mt-1 block text-xs text-slate-500">Kosongkan untuk format bawaan subjek.</span>
			</label>
			<label class="block text-sm">
				<span class="mb-1 block font-medium text-slate-800">Periode reset nomor urut</span>
				<select bind:value={resetPeriod} class={controlClass}>
					<option value="YEARLY">Setiap tahun</option>
					<option value="MONTHLY">Setiap bulan</option>
					<option value="NEVER">Tidak pernah reset</option>
				</select>
			</label>
			<label class="block text-sm">
				<span class="mb-1 block font-medium text-slate-800">Nomor urut berikutnya</span>
				<input type="number" min="1" bind:value={nextValue} class={controlClass} />
				<span class="mt-1 block text-xs text-slate-500">Dipakai bila lebih tinggi dari hitungan terakhir.</span>
			</label>
		</div>

		<label class="block text-sm">
			<span class="mb-1 block font-medium text-slate-800">Pola nomor</span>
			<span class="flex gap-2">
				<input
					type="text"
					bind:value={pattern}
					required
					class={controlMonoClass}
				/>
				<Button onclick={() => void runPreview()}>Pratinjau</Button>
			</span>
		</label>

		<div class="grid gap-3 sm:grid-cols-2">
			<label class="block text-sm">
				<span class="mb-1 block font-medium text-slate-800">Jumlah angka nomor urut</span>
				<input type="number" min="1" max="10" bind:value={padding} class={controlClass} />
			</label>
			<label class="block text-sm">
				<span class="mb-1 block font-medium text-slate-800">Keterangan (opsional)</span>
				<input type="text" bind:value={description} class={controlClass} />
			</label>
		</div>

		<div class="grid gap-3 sm:grid-cols-2">
			<label class="block text-sm">
				<span class="mb-1 block font-medium text-slate-800">Contoh kode unit</span>
				<input type="text" bind:value={previewUnitCode} placeholder="HUMAS" class={controlClass} />
			</label>
			<label class="block text-sm">
				<span class="mb-1 block font-medium text-slate-800">Contoh kode surat</span>
				<input type="text" bind:value={previewClassification} placeholder="UND" class={controlClass} />
			</label>
		</div>

		<div class="rounded-lg bg-teal-50/70 p-3 text-xs text-teal-950">
			Contoh hasil: <code class="font-mono font-semibold">{previewText || renderNumberPattern(pattern, Number(nextValue), Number(padding), new Date(), { classification: previewClassification, unitCode: previewUnitCode })}</code>
		</div>

		<div class="flex flex-wrap gap-1.5 text-xs">
			<span class="py-1 font-medium text-slate-600">Contoh pola surat:</span>
			<button type="button" class="min-h-10 rounded border border-slate-300 bg-white px-2.5 py-1 hover:border-teal-700 sm:min-h-8" onclick={() => (pattern = "{nomor}/{kode_unit}/{kode_surat}/{bulan_romawi}/{tahun}")}>Standar Indonesia</button>
			<button type="button" class="min-h-10 rounded border border-slate-300 bg-white px-2.5 py-1 hover:border-teal-700 sm:min-h-8" onclick={() => (pattern = "{kode_surat}/{nomor}/{bulan}/{tahun}")}>Ringkas Bulanan</button>
		</div>

		<div class="rounded-lg border border-slate-200 bg-slate-50 p-3">
			<p class="mb-1.5 text-xs font-semibold text-slate-700">Bagian yang bisa disisipkan. Ketuk untuk menambahkannya ke pola.</p>
			<div class="flex flex-wrap gap-1.5">
				{#each NUMBER_TOKENS as [tok, desc] (tok)}
					<button
						type="button"
						onclick={() => (pattern = `${pattern}${tok}`)}
						class="min-h-10 rounded border border-slate-300 bg-white px-2.5 py-1 text-left text-xs text-slate-800 hover:border-teal-600"
					>
						<span class="block font-mono">{tok}</span>
						<span class="block text-slate-500">{desc}</span>
					</button>
				{/each}
			</div>
		</div>
	</form>
	{#snippet footer()}
		<Button onclick={() => (dialogOpen = false)}>Batal</Button>
		<Button
			variant="primary"
			loading={saving}
			onclick={() => (document.getElementById("number-fmt-form") as HTMLFormElement | null)?.requestSubmit()}
		>
			Simpan format
		</Button>
	{/snippet}
</Dialog>
