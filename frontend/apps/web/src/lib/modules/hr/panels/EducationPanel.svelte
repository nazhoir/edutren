<script lang="ts">
// Education history of one employee. The last education on the profile is the highest level here.
import { LoadingState } from "@edutren/ui";
import { session } from "#lib";
import {
	downloadFile,
	isFileRef,
	uploadFile,
} from "../../../app/data/privateFile";
import {
	controlClass,
	fieldLabelClass,
	fieldLabelTextClass,
} from "../../../shared/ui/form/control";
import {
	Banner,
	Button,
	confirmDialog,
	Dialog,
	EmptyState,
} from "../../../shared/ui/index";
import { EDUCATION_LEVELS } from "../common";

interface Education {
	id: string;
	level: string;
	school_name: string | null;
	year_in: number | null;
	year_out: number;
	diploma_number: string | null;
	diploma_key: string | null;
}

const {
	employeeId,
	canWrite,
	onChange,
}: { employeeId: string; canWrite: boolean; onChange: () => void } = $props();

const base = $derived(
	`/api/v1/employees/${encodeURIComponent(employeeId)}/educations`,
);
let rows = $state<Education[] | null>(null);
let failed = $state<string | null>(null);
let busy = $state(false);
let open = $state(false);
let editing = $state<Education | null>(null);
let errors = $state<Record<string, string>>({});
let formError = $state<string | null>(null);
let file = $state<File | null>(null);
let form = $state(blank());

function blank() {
	return {
		level: "",
		school_name: "",
		year_in: "" as string | number,
		year_out: "" as string | number,
		diploma_number: "",
	};
}
const said = (e: unknown) =>
	e instanceof Error ? e.message : "Permintaan gagal.";

async function load() {
	failed = null;
	try {
		rows = await session.client.api<Education[]>(base);
	} catch (e) {
		failed = said(e);
	}
}
$effect(() => {
	void base;
	void load();
});

function edit(row: Education | null) {
	editing = row;
	form = row
		? {
				level: row.level,
				school_name: row.school_name ?? "",
				year_in: row.year_in ?? "",
				year_out: row.year_out,
				diploma_number: row.diploma_number ?? "",
			}
		: blank();
	file = null;
	errors = {};
	formError = null;
	open = true;
}

async function save(event: SubmitEvent) {
	event.preventDefault();
	busy = true;
	errors = {};
	formError = null;
	try {
		if (file && file.size > 2 * 1024 * 1024)
			throw new Error("Berkas ijazah maksimum 2 MB.");
		const diploma_key = file ? await uploadFile(file, "EMPLOYEE_DOCUMENT") : null;
		await session.client.apiWrite(
			editing ? `${base}/${encodeURIComponent(editing.id)}` : base,
			{
				method: editing ? "PATCH" : "POST",
				body: JSON.stringify({
					level: form.level,
					school_name: form.school_name,
					year_in: form.year_in === "" ? null : Number(form.year_in),
					year_out: form.year_out === "" ? null : Number(form.year_out),
					diploma_number: form.diploma_number || null,
					diploma_key,
				}),
			},
		);
		open = false;
		await load();
		onChange();
	} catch (e) {
		const listed = (
			e as { body?: { field_errors?: { field: string; issue: string }[] } }
		).body?.field_errors;
		errors = Object.fromEntries(
			(listed ?? []).map(({ field, issue }) => [field, issue]),
		);
		formError = said(e);
	} finally {
		busy = false;
	}
}

async function remove(row: Education) {
	const sure = await confirmDialog({
		title: "Hapus riwayat pendidikan?",
		message: `Jenjang ${row.level} akan dihapus dari riwayat pegawai ini.`,
		confirmLabel: "Hapus",
		tone: "danger",
	});
	if (!sure) return;
	try {
		await session.client.apiWrite(`${base}/${encodeURIComponent(row.id)}`, {
			method: "DELETE",
		});
		await load();
		onChange();
	} catch (e) {
		failed = said(e);
	}
}
</script>

{#snippet problem(name: string)}
	{#if errors[name]}<span class="text-sm text-rose-700">{errors[name]}</span>{/if}
{/snippet}

<section class="rounded-xl border border-slate-200 bg-white">
	<div class="flex flex-wrap items-center justify-between gap-3 border-b border-slate-200 px-5 py-3">
		<div>
			<h2 class="text-base font-semibold text-slate-900">Riwayat pendidikan</h2>
			<p class="text-sm text-slate-600">Jenjang tertinggi menjadi pendidikan terakhir pegawai.</p>
		</div>
		{#if canWrite}<Button size="sm" icon="plus" onclick={() => edit(null)}>Tambah jenjang</Button>{/if}
	</div>
	{#if failed}<div class="p-4"><Banner tone="danger">{failed}</Banner></div>{/if}
	{#if !rows}
		{#if !failed}<LoadingState label="Memuat riwayat pendidikan…" />{/if}
	{:else if rows.length === 0}
		<EmptyState title="Belum ada riwayat pendidikan" description="Tambahkan jenjang yang pernah ditempuh pegawai ini." />
	{:else}
		<ul class="divide-y divide-slate-100">
			{#each rows as row (row.id)}
				<li class="flex flex-wrap items-center justify-between gap-3 px-5 py-4 text-sm">
					<div>
						<p class="font-medium text-slate-900">{row.level} · {row.school_name ?? "Nama sekolah belum diisi"}</p>
						<p class="text-slate-600">
							{row.year_in ? `${row.year_in}–${row.year_out}` : `Lulus ${row.year_out}`}{row.diploma_number ? ` · Ijazah ${row.diploma_number}` : ""}
						</p>
					</div>
					<div class="flex gap-2">
						{#if isFileRef(row.diploma_key)}
							{@const scan = row.diploma_key}
							<Button size="sm" icon="download" onclick={() => void downloadFile(scan).catch((e) => (failed = said(e)))}>Ijazah</Button>
						{/if}
						{#if canWrite}
							<Button size="sm" onclick={() => edit(row)}>Ubah</Button>
							<Button size="sm" variant="danger" onclick={() => void remove(row)}>Hapus</Button>
						{/if}
					</div>
				</li>
			{/each}
		</ul>
	{/if}
</section>

<Dialog {open} title={editing ? "Ubah riwayat pendidikan" : "Tambah riwayat pendidikan"} onClose={() => (open = false)}>
	<form class="grid gap-3 sm:grid-cols-2" onsubmit={save}>
		{#if formError}<div class="sm:col-span-2"><Banner tone="danger">{formError}</Banner></div>{/if}
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Jenjang *</span>
			<select class={controlClass} bind:value={form.level} required>
				<option value="">— Pilih —</option>
				{#each EDUCATION_LEVELS as level (level.value)}<option value={level.value}>{level.label}</option>{/each}
				{#if form.level && !EDUCATION_LEVELS.some(({ value }) => value === form.level)}
					<option value={form.level}>{form.level}</option>
				{/if}
			</select>
			{@render problem("level")}
		</label>
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Nama sekolah/lembaga/PT *</span>
			<input class={controlClass} maxlength="200" bind:value={form.school_name} required />
			{@render problem("school_name")}
		</label>
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Tahun masuk</span>
			<input class={controlClass} type="number" min="1900" max="2100" bind:value={form.year_in} />
			{@render problem("year_in")}
		</label>
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Tahun lulus *</span>
			<input class={controlClass} type="number" min="1900" max="2100" bind:value={form.year_out} required />
			{@render problem("year_out")}
		</label>
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Nomor ijazah</span>
			<input class={controlClass} bind:value={form.diploma_number} />
			{@render problem("diploma_number")}
		</label>
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Scan ijazah</span>
			<input class={controlClass} type="file" accept="image/*,application/pdf" onchange={(e) => (file = e.currentTarget.files?.[0] ?? null)} />
			<span class="text-xs font-normal text-slate-500">{editing?.diploma_key ? "Sudah terunggah. Pilih berkas hanya untuk menggantinya." : "Wajib untuk SLTA ke atas, maksimum 2 MB."}</span>
			{@render problem("diploma_key")}
		</label>
		<div class="flex justify-end gap-2 sm:col-span-2">
			<Button onclick={() => (open = false)}>Batal</Button>
			<Button type="submit" variant="primary" loading={busy}>Simpan</Button>
		</div>
	</form>
</Dialog>
