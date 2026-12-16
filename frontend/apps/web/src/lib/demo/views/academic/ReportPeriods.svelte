<script lang="ts">
	// Periode pengisian rapor: 10 jenis, jadwal pengisian, status draf/aktif/selesai.
	// Mencerminkan halaman /rapor di aplikasi nyata (endpoint /academic/report-periods).
	import { dateId } from "../../core/format";
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { scoped } from "../../data/scope";
	import { ALL_UNITS, unitName } from "../../data/units";
	import { demo } from "../../state/demo.svelte";
	import { perform } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import Dialog from "../../ui/Dialog.svelte";
	import EmptyState from "../../ui/EmptyState.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import StatCard from "../../ui/StatCard.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";
	import type { CustomViewProps } from "../index";

	const { module, view }: CustomViewProps = $props();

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
	const STATUSES = [
		{ code: "DRAFT", label: "Draft" },
		{ code: "ACTIVE", label: "Aktif" },
		{ code: "COMPLETED", label: "Selesai" },
	];
	const typeLabel = (code: unknown) => REPORT_TYPES.find((t) => t.code === code)?.label ?? String(code ?? "—");
	const statusLabel = (code: unknown) => STATUSES.find((s) => s.code === code)?.label ?? String(code ?? "—");
	const semesterLabel = (code: unknown) => (code === "GENAP" ? "Genap" : "Ganjil");

	const base = $derived(`/demo/admin/modules/${module.code}`);
	const rows = $derived(scoped("rpt_report_periods").sort((a, b) => String(b.fill_starts_on).localeCompare(String(a.fill_starts_on))));
	const periods = $derived(scoped("edu_academic_periods").sort((a, b) => String(b.starts_on).localeCompare(String(a.starts_on))));
	const groups = $derived(scoped("edu_study_groups").sort((a, b) => String(a.name).localeCompare(String(b.name))));

	const multiUnit = $derived(demo.activeUnitId === ALL_UNITS);
	const canView = $derived(demo.can("ACADEMIC_READ"));
	const canWrite = $derived(demo.can("ACADEMIC_WRITE"));
	const canCreate = $derived(canWrite && demo.canFeature(view, "create") && !multiUnit);
	const canEdit = $derived(canWrite && demo.canFeature(view, "edit") && !multiUnit);
	const canDelete = $derived(canWrite && demo.canFeature(view, "delete") && !multiUnit);
	const editReason = $derived(canEdit ? null : !canWrite ? "Peran Anda tidak memiliki izin ACADEMIC_WRITE." : multiUnit ? "Pilih satu lembaga di bilah atas untuk mengubah rapor." : "Peran Anda tidak dapat mengubah rapor.");
	const deleteReason = $derived(canDelete ? null : !canWrite ? "Peran Anda tidak memiliki izin ACADEMIC_WRITE." : multiUnit ? "Pilih satu lembaga di bilah atas untuk menghapus rapor." : "Peran Anda tidak dapat menghapus rapor.");

	let q = $state("");
	let filterPeriod = $state("");
	let filterSemester = $state("");
	let filterGroup = $state("");
	let filterType = $state("");
	let filterStatus = $state("");
	let showForm = $state(false);
	let editingId = $state<string | null>(null);
	let formError = $state<string | null>(null);
	let busy = $state(false);
	let printTarget = $state<Row | null>(null);
	let form = $state(blankForm());

	function blankForm() {
		return { name: "", report_type: "HARIAN", period_id: "", semester: "GANJIL", study_group_id: "", fill_starts_on: "", fill_ends_on: "", status: "DRAFT", note: "" };
	}

	const summary = $derived({
		total: rows.length,
		active: rows.filter((r) => r.status === "ACTIVE").length,
		completed: rows.filter((r) => r.status === "COMPLETED").length,
		draft: rows.filter((r) => r.status === "DRAFT").length,
	});

	const visible = $derived.by(() => {
		const needle = q.trim().toLowerCase();
		return rows.filter((r) => {
			if (filterPeriod && r.period_id !== filterPeriod) return false;
			if (filterSemester && r.semester !== filterSemester) return false;
			if (filterGroup && r.study_group_id !== filterGroup) return false;
			if (filterType && r.report_type !== filterType) return false;
			if (filterStatus && r.status !== filterStatus) return false;
			if (!needle) return true;
			return [r.name, typeLabel(r.report_type), String(db.get("edu_academic_periods", r.period_id)?.name ?? ""), String(db.get("edu_study_groups", r.study_group_id)?.name ?? "")]
				.join(" ")
				.toLowerCase()
				.includes(needle);
		});
	});

	const formGroups = $derived(form.period_id ? groups.filter((g) => g.period_id === form.period_id) : groups);

	function resetForm() {
		form = blankForm();
		editingId = null;
		formError = null;
		showForm = false;
	}

	function startCreate() {
		form = blankForm();
		form.period_id = String(periods.find((p) => p.is_active === true)?.id ?? periods[0]?.id ?? "");
		editingId = null;
		formError = null;
		showForm = true;
	}

	function startEdit(row: Row) {
		form = {
			name: String(row.name ?? ""),
			report_type: String(row.report_type ?? "HARIAN"),
			period_id: String(row.period_id ?? ""),
			semester: String(row.semester ?? "GANJIL"),
			study_group_id: String(row.study_group_id ?? ""),
			fill_starts_on: String(row.fill_starts_on ?? ""),
			fill_ends_on: String(row.fill_ends_on ?? ""),
			status: String(row.status ?? "DRAFT"),
			note: String(row.note ?? ""),
		};
		editingId = row.id;
		formError = null;
		showForm = true;
	}

	async function save(event: SubmitEvent) {
		event.preventDefault();
		formError = null;
		if (multiUnit || !canWrite) return (formError = multiUnit ? "Pilih satu lembaga di bilah atas untuk menyimpan rapor." : "Peran Anda tidak memiliki izin ACADEMIC_WRITE.");
		const name = form.name.trim();
		if (!name) return (formError = "Nama rapor wajib diisi.");
		if (!form.period_id) return (formError = "Pilih tahun ajaran.");
		if (!form.fill_starts_on || !form.fill_ends_on) return (formError = "Tanggal mulai dan penutupan wajib diisi.");
		if (form.fill_starts_on > form.fill_ends_on) return (formError = "Tanggal penutupan harus setelah tanggal mulai.");
		if (rows.some((r) => String(r.name).toLowerCase() === name.toLowerCase() && r.id !== editingId)) return (formError = "Nama rapor sudah dipakai di lembaga ini.");
		const editing = editingId;
		busy = true;
		const res = await perform(
			() => {
				const payload = {
					name,
					report_type: form.report_type,
					period_id: form.period_id,
					semester: form.semester,
					study_group_id: form.study_group_id || null,
					fill_starts_on: form.fill_starts_on,
					fill_ends_on: form.fill_ends_on,
					status: form.status,
					note: form.note.trim() || null,
				};
				if (editing) db.update("rpt_report_periods", editing, payload);
				else db.insert("rpt_report_periods", { ...payload, scope_type: "INSTITUTION", scope_id: demo.activeUnitId });
			},
			{ success: editing ? "Rapor berhasil diperbarui." : "Rapor berhasil dibuat." },
		);
		busy = false;
		if (res.ok) showForm = false;
	}

	async function setStatus(row: Row, status: string) {
		busy = true;
		await perform(() => db.update("rpt_report_periods", row.id, { status }), { success: `Status rapor diubah menjadi ${statusLabel(status)}.` });
		busy = false;
	}

	async function remove(row: Row) {
		if (!window.confirm(`Hapus rapor "${String(row.name)}"?`)) return;
		busy = true;
		await perform(() => db.remove("rpt_report_periods", row.id), { success: "Rapor dihapus." });
		busy = false;
	}
</script>

<PageHeader title={view.label} description="Kelola jenis rapor, jadwal pengisian, dan status tiap kelas dalam satu tahun ajaran. Data contoh — perubahan kembali ke awal saat data demo direset." icon="file-text" crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: module.label, href: base }, { label: view.label }]}>
	{#snippet actions()}
		<Button variant="primary" icon="plus" onclick={startCreate} reason={!canCreate ? (!canWrite ? "Peran Anda tidak memiliki izin ACADEMIC_WRITE." : multiUnit ? "Pilih satu lembaga untuk menambah rapor." : "Peran Anda tidak memiliki akses tambah pada fitur ini.") : null}>Tambah Rapor</Button>
	{/snippet}
</PageHeader>

{#if !canView}
	<Banner tone="danger" title="Akses ditolak">Peran Anda tidak memiliki izin ACADEMIC_READ untuk membuka data rapor.</Banner>
{:else}
	{#if multiUnit}
		<div class="mb-4"><Banner tone="info" title="Tampilan seluruh yayasan">Daftar mencakup semua lembaga. Pilih satu lembaga di bilah atas untuk menambah atau mengubah rapor.</Banner></div>
	{/if}

	<div class="mb-5 grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
		<StatCard label="Jenis rapor" value={String(summary.total)} icon="file-text" tone="accent" />
		<StatCard label="Aktif" value={String(summary.active)} icon="clock" tone="success" hint="Pengisian sedang berjalan" />
		<StatCard label="Selesai" value={String(summary.completed)} icon="check-circle" tone="info" hint="Terkunci, siap dibagikan" />
		<StatCard label="Draft" value={String(summary.draft)} icon="edit" tone="warning" hint="Belum dimulai" />
	</div>

	{#if showForm}
		<form class="mb-5 grid gap-4 rounded-xl border border-teal-200 bg-teal-50/40 p-5 sm:grid-cols-2" onsubmit={save}>
			<div class="sm:col-span-2"><h2 class="text-base font-semibold text-slate-900">{editingId ? "Ubah Rapor" : "Rapor Baru"}</h2></div>
			<label class="block text-sm"><span class="mb-1 block font-medium text-slate-800">Nama rapor <span class="text-rose-600">*</span></span><input bind:value={form.name} required maxlength="120" class="min-h-11 w-full rounded-md border border-slate-300 px-3" /></label>
			<label class="block text-sm"><span class="mb-1 block font-medium text-slate-800">Jenis rapor</span><select bind:value={form.report_type} class="min-h-11 w-full rounded-md border border-slate-300 bg-white px-3">{#each REPORT_TYPES as type (type.code)}<option value={type.code}>{type.label}</option>{/each}</select></label>
			<label class="block text-sm"><span class="mb-1 block font-medium text-slate-800">Tahun ajaran</span><select bind:value={form.period_id} required class="min-h-11 w-full rounded-md border border-slate-300 bg-white px-3"><option value="">Pilih tahun ajaran</option>{#each periods as period (period.id)}<option value={period.id}>{String(period.name)}</option>{/each}</select></label>
			<label class="block text-sm"><span class="mb-1 block font-medium text-slate-800">Semester</span><select bind:value={form.semester} class="min-h-11 w-full rounded-md border border-slate-300 bg-white px-3"><option value="GANJIL">Ganjil</option><option value="GENAP">Genap</option></select></label>
			<label class="block text-sm"><span class="mb-1 block font-medium text-slate-800">Kelas</span><select bind:value={form.study_group_id} class="min-h-11 w-full rounded-md border border-slate-300 bg-white px-3"><option value="">Semua kelas</option>{#each formGroups as group (group.id)}<option value={group.id}>{String(group.name)}</option>{/each}</select></label>
			<label class="block text-sm"><span class="mb-1 block font-medium text-slate-800">Status</span><select bind:value={form.status} class="min-h-11 w-full rounded-md border border-slate-300 bg-white px-3">{#each STATUSES as status (status.code)}<option value={status.code}>{status.label}</option>{/each}</select></label>
			<label class="block text-sm"><span class="mb-1 block font-medium text-slate-800">Tanggal mulai pengisian</span><input type="date" bind:value={form.fill_starts_on} required class="min-h-11 w-full rounded-md border border-slate-300 px-3" /></label>
			<label class="block text-sm"><span class="mb-1 block font-medium text-slate-800">Tanggal penutupan</span><input type="date" bind:value={form.fill_ends_on} required class="min-h-11 w-full rounded-md border border-slate-300 px-3" /></label>
			<label class="block text-sm sm:col-span-2"><span class="mb-1 block font-medium text-slate-800">Keterangan</span><textarea bind:value={form.note} rows="2" maxlength="500" class="w-full rounded-md border border-slate-300 px-3 py-2"></textarea></label>
			{#if formError}<div class="sm:col-span-2"><Banner tone="danger" title="Periksa isian">{formError}</Banner></div>{/if}
			<div class="flex flex-wrap gap-3 sm:col-span-2">
				<Button type="submit" variant="primary" loading={busy}>{editingId ? "Simpan Perubahan" : "Simpan Rapor"}</Button>
				<Button onclick={resetForm}>Batal</Button>
			</div>
		</form>
	{/if}

	<form class="mb-4 grid gap-3 rounded-xl border border-slate-200 bg-white p-4 sm:grid-cols-2 lg:grid-cols-6" onsubmit={(event) => event.preventDefault()}>
		<label class="block text-sm sm:col-span-2"><span class="mb-1 block font-medium text-slate-800">Cari rapor</span><input bind:value={q} placeholder="Nama, jenis, atau kelas" class="min-h-11 w-full rounded-md border border-slate-300 px-3" /></label>
		<label class="block text-sm"><span class="mb-1 block font-medium text-slate-800">Tahun ajaran</span><select bind:value={filterPeriod} class="min-h-11 w-full rounded-md border border-slate-300 bg-white px-3"><option value="">Semua</option>{#each periods as period (period.id)}<option value={period.id}>{String(period.name)}</option>{/each}</select></label>
		<label class="block text-sm"><span class="mb-1 block font-medium text-slate-800">Semester</span><select bind:value={filterSemester} class="min-h-11 w-full rounded-md border border-slate-300 bg-white px-3"><option value="">Semua</option><option value="GANJIL">Ganjil</option><option value="GENAP">Genap</option></select></label>
		<label class="block text-sm"><span class="mb-1 block font-medium text-slate-800">Kelas</span><select bind:value={filterGroup} class="min-h-11 w-full rounded-md border border-slate-300 bg-white px-3"><option value="">Semua</option>{#each groups as group (group.id)}<option value={group.id}>{String(group.name)}</option>{/each}</select></label>
		<label class="block text-sm"><span class="mb-1 block font-medium text-slate-800">Jenis</span><select bind:value={filterType} class="min-h-11 w-full rounded-md border border-slate-300 bg-white px-3"><option value="">Semua</option>{#each REPORT_TYPES as type (type.code)}<option value={type.code}>{type.label}</option>{/each}</select></label>
		<label class="block text-sm"><span class="mb-1 block font-medium text-slate-800">Status</span><select bind:value={filterStatus} class="min-h-11 w-full rounded-md border border-slate-300 bg-white px-3"><option value="">Semua</option>{#each STATUSES as status (status.code)}<option value={status.code}>{status.label}</option>{/each}</select></label>
	</form>

	{#if rows.length === 0}
		<EmptyState icon="file-text" title="Belum ada rapor" description="Tambahkan rapor pertama dengan tombol Tambah Rapor.">
			<Button variant="primary" icon="plus" onclick={startCreate} reason={!canCreate ? "Peran Anda tidak dapat menambah rapor." : null}>Tambah Rapor</Button>
		</EmptyState>
	{:else if visible.length === 0}
		<EmptyState icon="search" title="Tidak ada rapor yang cocok" description="Ubah kata kunci atau filter untuk melihat rapor lain." />
	{:else}
		<div class="overflow-x-auto rounded-xl border border-slate-200 bg-white">
			<table class="w-full min-w-[960px] text-sm">
				<caption class="sr-only">Daftar rapor</caption>
				<thead class="bg-slate-50 text-left text-xs font-semibold uppercase text-slate-600">
					<tr>
						<th scope="col" class="px-4 py-3">Nama</th>
						<th scope="col" class="px-4 py-3">Jenis</th>
						<th scope="col" class="px-4 py-3">Tahun ajaran</th>
						<th scope="col" class="px-4 py-3">Semester</th>
						<th scope="col" class="px-4 py-3">Kelas</th>
						<th scope="col" class="px-4 py-3">Pengisian</th>
						<th scope="col" class="px-4 py-3">Status</th>
						<th scope="col" class="px-4 py-3">Aksi</th>
					</tr>
				</thead>
				<tbody class="divide-y divide-slate-100">
					{#each visible as row (row.id)}
						<tr>
							<td class="px-4 py-3">
								<p class="font-medium text-slate-900">{String(row.name)}</p>
								{#if row.note}<p class="mt-0.5 text-xs text-slate-500">{String(row.note)}</p>{/if}
								{#if multiUnit}<p class="mt-0.5 text-xs text-slate-500">{unitName(row.scope_id)}</p>{/if}
							</td>
							<td class="px-4 py-3">{typeLabel(row.report_type)}</td>
							<td class="px-4 py-3">{String(db.get("edu_academic_periods", row.period_id)?.name ?? "—")}</td>
							<td class="px-4 py-3">{semesterLabel(row.semester)}</td>
							<td class="px-4 py-3">{String(db.get("edu_study_groups", row.study_group_id)?.name ?? "Semua kelas")}</td>
							<td class="px-4 py-3 whitespace-nowrap">{dateId(row.fill_starts_on)} – {dateId(row.fill_ends_on)}</td>
							<td class="px-4 py-3"><StatusBadge value={row.status} label={statusLabel(row.status)} /></td>
							<td class="px-4 py-3">
								<div class="flex flex-wrap gap-2">
									<Button size="sm" variant="ghost" icon="printer" onclick={() => (printTarget = row)}>Cetak PDF</Button>
									<Button size="sm" variant="ghost" onclick={() => startEdit(row)} reason={editReason}>Ubah</Button>
									{#if row.status !== "ACTIVE"}<Button size="sm" variant="ghost" onclick={() => void setStatus(row, "ACTIVE")} reason={editReason}>Aktifkan</Button>{/if}
									{#if row.status !== "COMPLETED"}<Button size="sm" variant="ghost" onclick={() => void setStatus(row, "COMPLETED")} reason={editReason}>Selesaikan</Button>{/if}
									{#if row.status !== "DRAFT"}<Button size="sm" variant="ghost" onclick={() => void setStatus(row, "DRAFT")} reason={editReason}>Nonaktifkan</Button>{/if}
									<Button size="sm" variant="danger" onclick={() => void remove(row)} reason={deleteReason}>Hapus</Button>
								</div>
							</td>
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
	{/if}
{/if}

<Dialog open={!!printTarget} title="Pratinjau rapor" size="lg" onClose={() => (printTarget = null)}>
	{#if printTarget}
		<div class="space-y-4 text-sm">
			<div class="flex items-start justify-between gap-4 border-b border-slate-200 pb-3">
				<div>
					<p class="text-xs font-semibold uppercase tracking-wide text-slate-500">{unitName(printTarget.scope_id)}</p>
					<h3 class="mt-1 text-lg font-semibold text-slate-900">{String(printTarget.name)}</h3>
				</div>
				<StatusBadge value={printTarget.status} label={statusLabel(printTarget.status)} size="md" />
			</div>
			<dl class="grid gap-3 sm:grid-cols-2">
				<div><dt class="text-xs font-semibold uppercase text-slate-500">Jenis rapor</dt><dd class="mt-0.5">{typeLabel(printTarget.report_type)}</dd></div>
				<div><dt class="text-xs font-semibold uppercase text-slate-500">Tahun ajaran</dt><dd class="mt-0.5">{String(db.get("edu_academic_periods", printTarget.period_id)?.name ?? "—")} · {semesterLabel(printTarget.semester)}</dd></div>
				<div><dt class="text-xs font-semibold uppercase text-slate-500">Kelas</dt><dd class="mt-0.5">{String(db.get("edu_study_groups", printTarget.study_group_id)?.name ?? "Semua kelas")}</dd></div>
				<div><dt class="text-xs font-semibold uppercase text-slate-500">Pengisian</dt><dd class="mt-0.5">{dateId(printTarget.fill_starts_on)} – {dateId(printTarget.fill_ends_on)}</dd></div>
				<div class="sm:col-span-2"><dt class="text-xs font-semibold uppercase text-slate-500">Keterangan</dt><dd class="mt-0.5">{String(printTarget.note ?? "—")}</dd></div>
			</dl>
			<p class="text-xs text-slate-500">PDF contoh; di aplikasi nyata berkas dihasilkan server dengan hash SHA-256 dan QR verifikasi.</p>
		</div>
	{/if}
	{#snippet footer()}
		<Button icon="printer" onclick={() => window.print()}>Cetak</Button>
		<Button variant="primary" onclick={() => (printTarget = null)}>Tutup</Button>
	{/snippet}
</Dialog>
