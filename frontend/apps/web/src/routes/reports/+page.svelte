<script lang="ts">
import { EdutrenApiError } from "@edutren/api-client";
import { ErrorState, LoadingState } from "@edutren/ui";
import { onMount } from "svelte";
import { session } from "#lib";
import { homeCrumb } from "../../lib/app/shell/sessionNav";
import { goto } from "$app/navigation";
import { gotoLogin } from "../../lib/app/shell/navigation";
import { dateId } from "../../lib/shared/core/format";
import {
	controlClass,
	fieldLabelClass,
	fieldLabelTextClass,
} from "../../lib/shared/ui/form/control";
import {
	Banner,
	Button,
	confirmDialog,
	Dialog,
	EmptyState,
	Icon,
	PageHeader,
	Tabs,
	stackTable,
} from "../../lib/shared/ui/index";

type Status = "DRAFT" | "ACTIVE" | "COMPLETED";

interface ReportPeriod {
	id: string;
	name: string;
	report_type: string;
	period_id: string;
	period_name: string;
	semester: string;
	study_group_id: string | null;
	study_group_name: string | null;
	fill_starts_on: string;
	fill_ends_on: string;
	status: Status;
	note: string | null;
	created_at: string;
	updated_at: string;
}
interface AcademicPeriod {
	id: string;
	name: string;
}
interface StudyGroup {
	id: string;
	name: string;
	period_id: string;
}

const REPORT_TYPES: { code: string; label: string }[] = [
	{ code: "HARIAN", label: "Harian" },
	{ code: "MINGGUAN", label: "Mingguan" },
	{ code: "BULANAN", label: "Bulanan" },
	{ code: "PTS", label: "PTS" },
	{ code: "PAS", label: "PAS" },
	{ code: "PAT", label: "PAT" },
	{ code: "SEMESTER_GANJIL", label: "Semester Ganjil" },
	{ code: "SEMESTER_GENAP", label: "Semester Genap" },
	{ code: "KENAIKAN_KELAS", label: "Kenaikan Kelas" },
	{ code: "PROJEK", label: "Projek / Kokurikuler" },
];
const STATUSES: { code: Status; label: string }[] = [
	{ code: "DRAFT", label: "Draf" },
	{ code: "ACTIVE", label: "Aktif" },
	{ code: "COMPLETED", label: "Selesai" },
];

const typeLabel = (code: string) =>
	REPORT_TYPES.find((t) => t.code === code)?.label ?? code;
const statusLabel = (code: string) =>
	STATUSES.find((s) => s.code === code)?.label ?? code;
const statusClass = (code: string) =>
	code === "ACTIVE"
		? "border-teal-200 bg-teal-50 text-teal-800"
		: code === "COMPLETED"
			? "border-slate-300 bg-slate-100 text-slate-700"
			: "border-amber-200 bg-amber-50 text-amber-800";

let rows = $state<ReportPeriod[]>([]);
let periods = $state<AcademicPeriod[]>([]);
let groups = $state<StudyGroup[]>([]);
let loading = $state(true);
let busy = $state(false);
let errorMessage = $state<string | null>(null);
let notice = $state<string | null>(null);

let q = $state("");
let filterPeriod = $state("");
let filterSemester = $state("");
let filterGroup = $state("");
let filterType = $state("");
let filterStatus = $state("");

let showForm = $state(false);
let editingId = $state<string | null>(null);
let form = $state(blankForm());
let formError = $state<string | null>(null);
/** The form as opened; a difference means unsaved input. */
let pristine = "";
let actionError = $state<string | null>(null);

function blankForm() {
	return {
		name: "",
		report_type: "HARIAN",
		period_id: "",
		semester: "GANJIL",
		study_group_id: "",
		fill_starts_on: "",
		fill_ends_on: "",
		status: "DRAFT",
		note: "",
	};
}

function explain(error: unknown, fallback: string) {
	return error instanceof EdutrenApiError ? error.message : fallback;
}

/** The usual next step; any other status is set in the edit form. */
const NEXT: Record<Status, { status: Status; label: string }> = {
	DRAFT: { status: "ACTIVE", label: "Aktifkan" },
	ACTIVE: { status: "COMPLETED", label: "Selesaikan" },
	COMPLETED: { status: "ACTIVE", label: "Buka lagi" },
};
const filtered = $derived(
	Boolean(
		q.trim() ||
			filterPeriod ||
			filterSemester ||
			filterGroup ||
			filterType ||
			filterStatus,
	),
);
function clearFilters() {
	q = "";
	filterPeriod = "";
	filterSemester = "";
	filterGroup = "";
	filterType = "";
	filterStatus = "";
}

const summary = $derived({
	total: rows.length,
	active: rows.filter((row) => row.status === "ACTIVE").length,
	completed: rows.filter((row) => row.status === "COMPLETED").length,
	draft: rows.filter((row) => row.status === "DRAFT").length,
});

const visibleRows = $derived.by(() => {
	const needle = q.trim().toLowerCase();
	return rows.filter((row) => {
		if (filterPeriod && row.period_id !== filterPeriod) return false;
		if (filterSemester && row.semester !== filterSemester) return false;
		if (filterGroup && row.study_group_id !== filterGroup) return false;
		if (filterType && row.report_type !== filterType) return false;
		if (filterStatus && row.status !== filterStatus) return false;
		if (!needle) return true;
		return [
			row.name,
			typeLabel(row.report_type),
			row.period_name,
			row.study_group_name ?? "",
		]
			.join(" ")
			.toLowerCase()
			.includes(needle);
	});
});

const formGroups = $derived(
	form.period_id
		? groups.filter((group) => group.period_id === form.period_id)
		: groups,
);

async function load() {
	if (!session.hasSession()) {
		await gotoLogin();
		return;
	}
	loading = true;
	errorMessage = null;
	try {
		[rows, periods, groups] = await Promise.all([
			session.client.request<ReportPeriod[]>("/academic/report-periods"),
			session.client.request<AcademicPeriod[]>("/academic/periods"),
			session.client.request<StudyGroup[]>("/academic/study-groups"),
		]);
	} catch (error) {
		errorMessage = explain(error, "Gagal memuat data rapor.");
	} finally {
		loading = false;
	}
}

async function requestClose() {
	if (busy) return;
	if (
		JSON.stringify(form) !== pristine &&
		!(await confirmDialog({
			title: "Buang isian?",
			message: "Data yang sudah Anda ketik belum disimpan.",
			confirmLabel: "Buang isian",
			cancelLabel: "Lanjut mengisi",
		}))
	)
		return;
	resetForm();
}

function resetForm() {
	form = blankForm();
	editingId = null;
	showForm = false;
}

function startCreate() {
	form = blankForm();
	if (periods.length > 0) form.period_id = periods[0].id;
	editingId = null;
	pristine = JSON.stringify(form);
	formError = null;
	showForm = true;
	notice = null;
}

function startEdit(row: ReportPeriod) {
	form = {
		name: row.name,
		report_type: row.report_type,
		period_id: row.period_id,
		semester: row.semester,
		study_group_id: row.study_group_id ?? "",
		fill_starts_on: row.fill_starts_on,
		fill_ends_on: row.fill_ends_on,
		status: row.status,
		note: row.note ?? "",
	};
	editingId = row.id;
	pristine = JSON.stringify(form);
	formError = null;
	showForm = true;
	notice = null;
}

async function submit(event: SubmitEvent) {
	event.preventDefault();
	busy = true;
	formError = null;
	notice = null;
	try {
		const payload = {
			name: form.name,
			report_type: form.report_type,
			period_id: form.period_id,
			semester: form.semester,
			study_group_id: form.study_group_id || null,
			fill_starts_on: form.fill_starts_on,
			fill_ends_on: form.fill_ends_on,
			status: form.status,
			note: form.note.trim() || null,
		};
		if (editingId) {
			await session.client.request(`/academic/report-periods/${editingId}`, {
				method: "PATCH",
				body: JSON.stringify(payload),
			});
			notice = "Periode rapor diperbarui.";
		} else {
			await session.client.request("/academic/report-periods", {
				method: "POST",
				body: JSON.stringify(payload),
			});
			notice = "Periode rapor dibuat.";
		}
		resetForm();
		await load();
	} catch (error) {
		formError = explain(error, "Gagal menyimpan rapor.");
	} finally {
		busy = false;
	}
}

async function updateStatus(row: ReportPeriod, status: Status) {
	busy = true;
	actionError = null;
	notice = null;
	try {
		await session.client.request(`/academic/report-periods/${row.id}`, {
			method: "PATCH",
			body: JSON.stringify({ status }),
		});
		notice = `Status diubah menjadi ${statusLabel(status)}.`;
		await load();
	} catch (error) {
		actionError = explain(error, "Gagal mengubah status rapor.");
	} finally {
		busy = false;
	}
}

async function remove(row: ReportPeriod) {
	if (
		!(await confirmDialog({
			title: "Hapus periode rapor?",
			message: `"${row.name}" akan dihapus.`,
		}))
	)
		return;
	busy = true;
	actionError = null;
	notice = null;
	try {
		await session.client.request(`/academic/report-periods/${row.id}`, {
			method: "DELETE",
		});
		notice = "Periode rapor dihapus.";
		await load();
	} catch (error) {
		actionError = explain(error, "Gagal menghapus rapor.");
	} finally {
		busy = false;
	}
}

onMount(() => {
	void load();
});
</script>

<svelte:head>
	<title>Periode rapor | Edutren</title>
</svelte:head>

<div class="space-y-4">
	<PageHeader
		title="Periode rapor"
		description="Atur kapan nilai rapor diisi dan kelas mana yang ikut."
		icon="file-text"
		crumbs={[homeCrumb(), { label: "Periode rapor" }]}
	>
		{#snippet actions()}
			<Button variant="primary" icon="plus" onclick={startCreate}>Tambah periode</Button>
		{/snippet}
	</PageHeader>

	{#if notice}<Banner tone="success" onDismiss={() => (notice = null)}>{notice}</Banner>{/if}
	{#if actionError}<Banner tone="danger" onDismiss={() => (actionError = null)}>{actionError}</Banner>{/if}

	{#if errorMessage}
		<ErrorState message={errorMessage} onRetry={() => void load()} />
	{:else if loading}
		<LoadingState label="Memuat periode rapor…" />
	{:else if rows.length === 0}
		<EmptyState title="Belum ada periode rapor" description="Buat periode pertama agar guru dapat mulai mengisi nilai rapor.">
			<Button variant="primary" icon="plus" onclick={startCreate}>Tambah periode</Button>
		</EmptyState>
	{:else}
		<Tabs
			label="Status"
			active={filterStatus}
			onChange={(key) => (filterStatus = key as typeof filterStatus)}
			tabs={[
				{ key: "", label: "Semua", count: summary.total },
				{ key: "ACTIVE", label: "Aktif", count: summary.active },
				{ key: "DRAFT", label: "Draf", count: summary.draft },
				{ key: "COMPLETED", label: "Selesai", count: summary.completed },
			]}
		/>
		<div class="grid grid-cols-2 gap-3 lg:grid-cols-5">
		<label class="{fieldLabelClass} col-span-2 lg:col-span-1">
			<span class={fieldLabelTextClass}>Cari</span>
			<input type="search" bind:value={q} placeholder="Nama atau kelas" class={controlClass} />
		</label>
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Tahun ajaran</span>
			<select bind:value={filterPeriod} class={controlClass}>
				<option value="">Semua</option>
				{#each periods as period (period.id)}
					<option value={period.id}>{period.name}</option>
				{/each}
			</select>
		</label>
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Semester</span>
			<select bind:value={filterSemester} class={controlClass}>
				<option value="">Semua</option>
				<option value="GANJIL">Ganjil</option>
				<option value="GENAP">Genap</option>
			</select>
		</label>
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Kelas</span>
			<select bind:value={filterGroup} class={controlClass}>
				<option value="">Semua</option>
				{#each groups as group (group.id)}
					<option value={group.id}>{group.name}</option>
				{/each}
			</select>
		</label>
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Jenis</span>
			<select bind:value={filterType} class={controlClass}>
				<option value="">Semua</option>
				{#each REPORT_TYPES as type (type.code)}
					<option value={type.code}>{type.label}</option>
				{/each}
			</select>
		</label>
		</div>

		{#if visibleRows.length === 0}
			<EmptyState title="Tidak ada yang cocok" description="Ubah kata kunci atau pilihan di atas.">
				{#if filtered}<Button onclick={clearFilters}>Tampilkan semua</Button>{/if}
			</EmptyState>
		{:else}
		<div class="overflow-x-auto rounded-lg border border-slate-200 bg-white">
			<table {@attach stackTable} class="w-full min-w-[860px] text-left text-sm">
				<caption class="sr-only">Daftar periode rapor</caption>
				<thead class="border-b border-slate-200 bg-slate-50 text-xs font-semibold text-slate-600">
					<tr>
						<th scope="col" class="px-4 py-3">Nama</th>
						<th scope="col" class="px-4 py-3">Semester</th>
						<th scope="col" class="px-4 py-3">Kelas</th>
						<th scope="col" class="px-4 py-3">Pengisian</th>
						<th scope="col" class="px-4 py-3">Status</th>
						<th scope="col" class="px-4 py-3"><span class="sr-only">Aksi</span></th>
					</tr>
				</thead>
				<tbody class="divide-y divide-slate-100">
					{#each visibleRows as row (row.id)}
						<tr>
							<td class="px-4 py-2.5">
								<p class="font-medium text-slate-900">{row.name}</p>
								<p class="text-xs text-slate-600">{typeLabel(row.report_type)}{row.note ? ` · ${row.note}` : ""}</p>
							</td>
							<td class="px-4 py-2.5 text-slate-800">{row.period_name}</td>
							<td class="px-4 py-2.5 text-slate-800">{row.study_group_name ?? "Semua kelas"}</td>
							<td class="px-4 py-2.5 whitespace-nowrap text-slate-800">{dateId(row.fill_starts_on)} – {dateId(row.fill_ends_on)}</td>
							<td class="px-4 py-2.5">
								<span class="inline-flex rounded-full border px-2.5 py-0.5 text-xs font-semibold {statusClass(row.status)}">{statusLabel(row.status)}</span>
							</td>
							<td class="px-4 py-1.5">
								<div class="flex items-center justify-end gap-1 whitespace-nowrap">
									<Button size="sm" disabled={busy} onclick={() => void updateStatus(row, NEXT[row.status].status)}>{NEXT[row.status].label}</Button>
									<a href={session.client.moduleFileUrl("academic/report-periods", row.id, "pdf")} target="_blank" rel="noopener noreferrer" title="Buka PDF" aria-label="Buka PDF {row.name}" class="grid size-9 cursor-pointer place-items-center rounded-md text-slate-500 hover:bg-slate-100 disabled:cursor-not-allowed disabled:opacity-60"><Icon name="file-text" size={16} /></a>
									<button type="button" title="Ubah" aria-label="Ubah {row.name}" disabled={busy} onclick={() => startEdit(row)} class="grid size-9 cursor-pointer place-items-center rounded-md text-slate-500 hover:bg-slate-100 disabled:cursor-not-allowed disabled:opacity-60"><Icon name="edit" size={16} /></button>
									<button type="button" title="Hapus" aria-label="Hapus {row.name}" disabled={busy} onclick={() => void remove(row)} class="grid size-9 cursor-pointer place-items-center rounded-md text-slate-500 hover:bg-rose-50 hover:text-rose-700 disabled:cursor-not-allowed disabled:opacity-60"><Icon name="trash" size={16} /></button>
								</div>
							</td>
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
		{/if}
	{/if}
</div>

<Dialog open={showForm} size="lg" title={editingId ? "Ubah periode rapor" : "Tambah periode rapor"} onClose={() => void requestClose()}>
	<form id="report-period-form" onsubmit={submit} class="grid gap-4 sm:grid-cols-2">
		{#if formError}<div class="sm:col-span-2"><Banner tone="danger">{formError}</Banner></div>{/if}
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Nama rapor</span>
			<input bind:value={form.name} required maxlength="120" class={controlClass} />
		</label>
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Jenis rapor</span>
			<select bind:value={form.report_type} class={controlClass}>
				{#each REPORT_TYPES as type (type.code)}
					<option value={type.code}>{type.label}</option>
				{/each}
			</select>
		</label>
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Tahun ajaran</span>
			<select bind:value={form.period_id} required class={controlClass}>
				<option value="">Pilih tahun ajaran</option>
				{#each periods as period (period.id)}
					<option value={period.id}>{period.name}</option>
				{/each}
			</select>
		</label>
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Semester</span>
			<select bind:value={form.semester} class={controlClass}>
				<option value="GANJIL">Ganjil</option>
				<option value="GENAP">Genap</option>
			</select>
		</label>
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Kelas</span>
			<select bind:value={form.study_group_id} class={controlClass}>
				<option value="">Semua kelas</option>
				{#each formGroups as group (group.id)}
					<option value={group.id}>{group.name}</option>
				{/each}
			</select>
		</label>
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Status</span>
			<select bind:value={form.status} class={controlClass}>
				{#each STATUSES as status (status.code)}
					<option value={status.code}>{status.label}</option>
				{/each}
			</select>
		</label>
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Pengisian mulai</span>
			<input type="date" bind:value={form.fill_starts_on} required class={controlClass} />
		</label>
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Pengisian ditutup</span>
			<input type="date" bind:value={form.fill_ends_on} required class={controlClass} />
		</label>
		<label class="block text-sm sm:col-span-2">
			<span class={fieldLabelTextClass}>Keterangan (opsional)</span>
			<textarea bind:value={form.note} rows="2" maxlength="500" class="{controlClass} py-2"></textarea>
		</label>
	</form>
	{#snippet footer()}
		<Button disabled={busy} onclick={() => void requestClose()}>Batal</Button>
		<Button variant="primary" loading={busy} onclick={() => (document.getElementById("report-period-form") as HTMLFormElement | null)?.requestSubmit()}>{editingId ? "Simpan perubahan" : "Simpan"}</Button>
	{/snippet}
</Dialog>
