<script lang="ts">
	import { onMount } from "svelte";
	import { goto } from "$app/navigation";
	import { PostrenApiError } from "@postren/api-client";
	import { EmptyState, ErrorState, LoadingState } from "@postren/ui";
	import { session } from "#lib";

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
		{ code: "DRAFT", label: "Draft" },
		{ code: "ACTIVE", label: "Aktif" },
		{ code: "COMPLETED", label: "Selesai" },
	];

	const typeLabel = (code: string) => REPORT_TYPES.find((t) => t.code === code)?.label ?? code;
	const statusLabel = (code: string) => STATUSES.find((s) => s.code === code)?.label ?? code;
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
		return error instanceof PostrenApiError ? error.message : fallback;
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
			return [row.name, typeLabel(row.report_type), row.period_name, row.study_group_name ?? ""]
				.join(" ")
				.toLowerCase()
				.includes(needle);
		});
	});

	const formGroups = $derived(
		form.period_id ? groups.filter((group) => group.period_id === form.period_id) : groups,
	);

	async function load() {
		if (!session.hasSession()) {
			await goto("/login");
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

	function resetForm() {
		form = blankForm();
		editingId = null;
		showForm = false;
	}

	function startCreate() {
		form = blankForm();
		if (periods.length > 0) form.period_id = periods[0].id;
		editingId = null;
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
		showForm = true;
		notice = null;
	}

	async function submit(event: SubmitEvent) {
		event.preventDefault();
		busy = true;
		errorMessage = null;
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
				notice = "Rapor berhasil diperbarui.";
			} else {
				await session.client.request("/academic/report-periods", {
					method: "POST",
					body: JSON.stringify(payload),
				});
				notice = "Rapor berhasil dibuat.";
			}
			resetForm();
			await load();
		} catch (error) {
			errorMessage = explain(error, "Gagal menyimpan rapor.");
		} finally {
			busy = false;
		}
	}

	async function updateStatus(row: ReportPeriod, status: Status) {
		busy = true;
		errorMessage = null;
		notice = null;
		try {
			await session.client.request(`/academic/report-periods/${row.id}`, {
				method: "PATCH",
				body: JSON.stringify({ status }),
			});
			notice = `Status rapor diubah menjadi ${statusLabel(status)}.`;
			await load();
		} catch (error) {
			errorMessage = explain(error, "Gagal mengubah status rapor.");
		} finally {
			busy = false;
		}
	}

	async function remove(row: ReportPeriod) {
		if (!window.confirm(`Hapus rapor "${row.name}"?`)) return;
		busy = true;
		errorMessage = null;
		notice = null;
		try {
			await session.client.request(`/academic/report-periods/${row.id}`, { method: "DELETE" });
			notice = "Rapor dihapus.";
			await load();
		} catch (error) {
			errorMessage = explain(error, "Gagal menghapus rapor.");
		} finally {
			busy = false;
		}
	}

	onMount(() => {
		void load();
	});
</script>

<svelte:head>
	<title>Rapor | Postren</title>
</svelte:head>

<div class="space-y-6">
	<div class="flex flex-col gap-3 sm:flex-row sm:items-end sm:justify-between">
		<div>
			<h1 class="text-2xl font-bold text-slate-900">Rapor</h1>
			<p class="mt-1 text-sm text-slate-600">
				Kelola jenis rapor, jadwal pengisian, dan status tiap kelas dalam satu tahun ajaran.
			</p>
		</div>
		<button
			type="button"
			onclick={startCreate}
			class="min-h-11 cursor-pointer rounded-md bg-teal-700 px-5 py-2.5 text-sm font-semibold text-white hover:bg-teal-800 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-teal-700"
		>
			Tambah Rapor
		</button>
	</div>

	{#if notice}
		<div role="status" class="rounded-lg border border-teal-200 bg-teal-50 px-4 py-3 text-sm font-medium text-teal-900">
			{notice}
		</div>
	{/if}
	{#if errorMessage}
		<ErrorState message={errorMessage} onRetry={() => void load()} />
	{/if}

	<div class="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
		{#each [["Jenis rapor", summary.total], ["Aktif", summary.active], ["Selesai", summary.completed], ["Draft", summary.draft]] as [label, value] (label)}
			<div class="rounded-xl border border-slate-200 bg-white p-4">
				<p class="text-xs font-semibold uppercase tracking-wide text-slate-500">{label}</p>
				<p class="mt-2 text-3xl font-bold tabular-nums text-slate-900">{value}</p>
			</div>
		{/each}
	</div>

	{#if showForm}
		<form onsubmit={submit} class="grid gap-4 rounded-xl border border-teal-200 bg-teal-50/40 p-5 sm:grid-cols-2">
			<div class="sm:col-span-2">
				<h2 class="text-base font-semibold text-slate-900">{editingId ? "Ubah Rapor" : "Rapor Baru"}</h2>
			</div>
			<label class="block text-sm">
				<span class="font-medium text-slate-800">Nama rapor</span>
				<input bind:value={form.name} required maxlength="120" class="mt-1 block min-h-11 w-full rounded-md border border-slate-300 px-3 py-2 text-sm text-slate-900" />
			</label>
			<label class="block text-sm">
				<span class="font-medium text-slate-800">Jenis rapor</span>
				<select bind:value={form.report_type} class="mt-1 block min-h-11 w-full rounded-md border border-slate-300 bg-white px-3 py-2 text-sm text-slate-900">
					{#each REPORT_TYPES as type (type.code)}
						<option value={type.code}>{type.label}</option>
					{/each}
				</select>
			</label>
			<label class="block text-sm">
				<span class="font-medium text-slate-800">Tahun ajaran</span>
				<select bind:value={form.period_id} required class="mt-1 block min-h-11 w-full rounded-md border border-slate-300 bg-white px-3 py-2 text-sm text-slate-900">
					<option value="">Pilih tahun ajaran</option>
					{#each periods as period (period.id)}
						<option value={period.id}>{period.name}</option>
					{/each}
				</select>
			</label>
			<label class="block text-sm">
				<span class="font-medium text-slate-800">Semester</span>
				<select bind:value={form.semester} class="mt-1 block min-h-11 w-full rounded-md border border-slate-300 bg-white px-3 py-2 text-sm text-slate-900">
					<option value="GANJIL">Ganjil</option>
					<option value="GENAP">Genap</option>
				</select>
			</label>
			<label class="block text-sm">
				<span class="font-medium text-slate-800">Kelas</span>
				<select bind:value={form.study_group_id} class="mt-1 block min-h-11 w-full rounded-md border border-slate-300 bg-white px-3 py-2 text-sm text-slate-900">
					<option value="">Semua kelas</option>
					{#each formGroups as group (group.id)}
						<option value={group.id}>{group.name}</option>
					{/each}
				</select>
			</label>
			<label class="block text-sm">
				<span class="font-medium text-slate-800">Status</span>
				<select bind:value={form.status} class="mt-1 block min-h-11 w-full rounded-md border border-slate-300 bg-white px-3 py-2 text-sm text-slate-900">
					{#each STATUSES as status (status.code)}
						<option value={status.code}>{status.label}</option>
					{/each}
				</select>
			</label>
			<label class="block text-sm">
				<span class="font-medium text-slate-800">Tanggal mulai pengisian</span>
				<input type="date" bind:value={form.fill_starts_on} required class="mt-1 block min-h-11 w-full rounded-md border border-slate-300 px-3 py-2 text-sm text-slate-900" />
			</label>
			<label class="block text-sm">
				<span class="font-medium text-slate-800">Tanggal penutupan</span>
				<input type="date" bind:value={form.fill_ends_on} required class="mt-1 block min-h-11 w-full rounded-md border border-slate-300 px-3 py-2 text-sm text-slate-900" />
			</label>
			<label class="block text-sm sm:col-span-2">
				<span class="font-medium text-slate-800">Keterangan</span>
				<textarea bind:value={form.note} rows="2" maxlength="500" class="mt-1 block w-full rounded-md border border-slate-300 px-3 py-2 text-sm text-slate-900"></textarea>
			</label>
			<div class="flex flex-wrap gap-3 sm:col-span-2">
				<button type="submit" disabled={busy} class="min-h-11 cursor-pointer rounded-md bg-teal-700 px-5 py-2.5 text-sm font-semibold text-white hover:bg-teal-800 disabled:cursor-not-allowed disabled:opacity-60">
					{busy ? "Menyimpan..." : editingId ? "Simpan Perubahan" : "Simpan Rapor"}
				</button>
				<button type="button" onclick={resetForm} class="min-h-11 cursor-pointer rounded-md border border-slate-300 bg-white px-4 py-2 text-sm font-medium text-slate-700 hover:bg-slate-50">
					Batal
				</button>
			</div>
		</form>
	{/if}

	<form onsubmit={(event) => event.preventDefault()} class="grid gap-3 rounded-xl border border-slate-200 bg-white p-4 sm:grid-cols-2 lg:grid-cols-6">
		<label class="block text-sm sm:col-span-2">
			<span class="font-medium text-slate-800">Cari rapor</span>
			<input bind:value={q} placeholder="Nama, jenis, atau kelas" class="mt-1 block min-h-11 w-full rounded-md border border-slate-300 px-3 py-2 text-sm text-slate-900" />
		</label>
		<label class="block text-sm">
			<span class="font-medium text-slate-800">Tahun ajaran</span>
			<select bind:value={filterPeriod} class="mt-1 block min-h-11 w-full rounded-md border border-slate-300 bg-white px-3 py-2 text-sm text-slate-900">
				<option value="">Semua</option>
				{#each periods as period (period.id)}
					<option value={period.id}>{period.name}</option>
				{/each}
			</select>
		</label>
		<label class="block text-sm">
			<span class="font-medium text-slate-800">Semester</span>
			<select bind:value={filterSemester} class="mt-1 block min-h-11 w-full rounded-md border border-slate-300 bg-white px-3 py-2 text-sm text-slate-900">
				<option value="">Semua</option>
				<option value="GANJIL">Ganjil</option>
				<option value="GENAP">Genap</option>
			</select>
		</label>
		<label class="block text-sm">
			<span class="font-medium text-slate-800">Kelas</span>
			<select bind:value={filterGroup} class="mt-1 block min-h-11 w-full rounded-md border border-slate-300 bg-white px-3 py-2 text-sm text-slate-900">
				<option value="">Semua</option>
				{#each groups as group (group.id)}
					<option value={group.id}>{group.name}</option>
				{/each}
			</select>
		</label>
		<label class="block text-sm">
			<span class="font-medium text-slate-800">Jenis</span>
			<select bind:value={filterType} class="mt-1 block min-h-11 w-full rounded-md border border-slate-300 bg-white px-3 py-2 text-sm text-slate-900">
				<option value="">Semua</option>
				{#each REPORT_TYPES as type (type.code)}
					<option value={type.code}>{type.label}</option>
				{/each}
			</select>
		</label>
		<label class="block text-sm">
			<span class="font-medium text-slate-800">Status</span>
			<select bind:value={filterStatus} class="mt-1 block min-h-11 w-full rounded-md border border-slate-300 bg-white px-3 py-2 text-sm text-slate-900">
				<option value="">Semua</option>
				{#each STATUSES as status (status.code)}
					<option value={status.code}>{status.label}</option>
				{/each}
			</select>
		</label>
	</form>

	{#if loading}
		<LoadingState label="Memuat rapor..." />
	{:else if rows.length === 0}
		<EmptyState
			title="Belum ada rapor"
			description="Tambahkan rapor pertama dengan tombol Tambah Rapor."
			actionLabel="Tambah Rapor"
			onAction={startCreate}
		/>
	{:else if visibleRows.length === 0}
		<EmptyState
			title="Tidak ada rapor yang cocok"
			description="Ubah kata kunci atau filter untuk melihat rapor lain."
		/>
	{:else}
		<div class="overflow-x-auto rounded-xl border border-slate-200 bg-white">
			<table class="w-full min-w-[900px] text-left text-sm">
				<caption class="sr-only">Daftar rapor</caption>
				<thead class="bg-slate-50 text-xs font-semibold uppercase text-slate-600">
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
					{#each visibleRows as row (row.id)}
						<tr>
							<td class="px-4 py-3">
								<p class="font-medium text-slate-900">{row.name}</p>
								{#if row.note}<p class="mt-0.5 text-xs text-slate-500">{row.note}</p>{/if}
							</td>
							<td class="px-4 py-3 text-slate-800">{typeLabel(row.report_type)}</td>
							<td class="px-4 py-3 text-slate-800">{row.period_name}</td>
							<td class="px-4 py-3 text-slate-800">{row.semester === "GANJIL" ? "Ganjil" : "Genap"}</td>
							<td class="px-4 py-3 text-slate-800">{row.study_group_name ?? "Semua kelas"}</td>
							<td class="px-4 py-3 whitespace-nowrap text-slate-800">{row.fill_starts_on} &ndash; {row.fill_ends_on}</td>
							<td class="px-4 py-3">
								<span class="inline-flex rounded-full border px-2.5 py-1 text-xs font-semibold {statusClass(row.status)}">{statusLabel(row.status)}</span>
							</td>
							<td class="px-4 py-3">
								<div class="flex flex-wrap gap-2">
									<a
										href={session.client.moduleFileUrl("academic/report-periods", row.id, "pdf")}
										target="_blank"
										rel="noopener"
										class="inline-flex min-h-11 items-center rounded-md border border-slate-300 px-3 py-2 text-xs font-medium text-slate-700 hover:bg-slate-50"
									>
										PDF
									</a>
									<button type="button" onclick={() => startEdit(row)} disabled={busy} class="min-h-11 cursor-pointer rounded-md border border-slate-300 px-3 py-2 text-xs font-medium text-slate-700 hover:bg-slate-50 disabled:cursor-not-allowed disabled:opacity-60">
										Ubah
									</button>
									{#if row.status !== "ACTIVE"}
										<button type="button" onclick={() => void updateStatus(row, "ACTIVE")} disabled={busy} class="min-h-11 cursor-pointer rounded-md border border-teal-300 px-3 py-2 text-xs font-medium text-teal-800 hover:bg-teal-50 disabled:cursor-not-allowed disabled:opacity-60">
											Aktifkan
										</button>
									{/if}
									{#if row.status !== "COMPLETED"}
										<button type="button" onclick={() => void updateStatus(row, "COMPLETED")} disabled={busy} class="min-h-11 cursor-pointer rounded-md border border-slate-300 px-3 py-2 text-xs font-medium text-slate-700 hover:bg-slate-50 disabled:cursor-not-allowed disabled:opacity-60">
											Selesaikan
										</button>
									{/if}
									{#if row.status !== "DRAFT"}
										<button type="button" onclick={() => void updateStatus(row, "DRAFT")} disabled={busy} class="min-h-11 cursor-pointer rounded-md border border-amber-300 px-3 py-2 text-xs font-medium text-amber-800 hover:bg-amber-50 disabled:cursor-not-allowed disabled:opacity-60">
											Nonaktifkan
										</button>
									{/if}
									<button type="button" onclick={() => void remove(row)} disabled={busy} class="min-h-11 cursor-pointer rounded-md border border-rose-300 px-3 py-2 text-xs font-medium text-rose-800 hover:bg-rose-50 disabled:cursor-not-allowed disabled:opacity-60">
										Hapus
									</button>
								</div>
							</td>
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
	{/if}
</div>
