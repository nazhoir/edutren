<script lang="ts">
// Who teaches what for how many hours, one class at a time, saved in one go.
import { session } from "#lib";
import { controlClass } from "../../../../shared/ui/form/control";
import {
	Banner,
	Button,
	confirmDialog,
	Dialog,
	EmptyState,
	Icon,
} from "../../../../shared/ui/index";
import ClassPicker from "./ClassPicker.svelte";
import GroupRoster from "./GroupRoster.svelte";
import {
	type AssignmentDraft,
	type Board,
	belongsTo,
	DAY_NAMES,
	draftProblem,
	lessonsOf,
} from "./timetable";

const {
	board,
	canWrite,
	groupId,
	onGroup,
	onDirty,
	onSaved,
	onDays,
	onCode,
}: {
	board: Board;
	canWrite: boolean;
	groupId: string;
	onGroup: (id: string) => Promise<void>;
	onDirty: (dirty: boolean) => void;
	onSaved: (message: string) => Promise<void>;
	onDays: (teacherId: string, days: number[]) => void;
	onCode: (teacherId: string, code: string) => void;
} = $props();

let nextKey = 0;
const key = () => `row-${nextKey++}`;

const saved = $derived(board.assignments.filter((a) => a.group_id === groupId));
/** Starts over from the saved rows whenever another class or fresh data arrives. */
let rows = $derived<AssignmentDraft[]>(
	saved.map((a) => ({
		key: a.id,
		id: a.id,
		subject_id: a.subject_id,
		employee_id: a.employee_id,
		weekly_hours: a.weekly_hours,
		group_label: a.group_label ?? "",
	})),
);
/** Typed changes that a reload would throw away. */
let dirty = $derived.by(() => {
	void saved;
	return false;
});
let dividing = $state<string | null>(null);
let error = $state<string | null>(null);
let saving = $state(false);
let copyOpen = $state(false);
let copyFrom = $state("");
let search = $state("");
let savingDays = $state<string | null>(null);
let daysError = $state<string | null>(null);
let savingCode = $state<string | null>(null);

const group = $derived(board.groups.find((g) => g.id === groupId));
const total = $derived(
	rows.reduce((sum, r) => sum + (Number(r.weekly_hours) || 0), 0),
);
const capacity = $derived(
	board.school_days.reduce((sum, day) => sum + lessonsOf(board, day).length, 0),
);
const missing = $derived(
	board.subjects.filter((s) => !rows.some((r) => r.subject_id === s.id)),
);
const copySources = $derived(
	board.groups.filter(
		(g) =>
			g.id !== groupId && board.assignments.some((a) => a.group_id === g.id),
	),
);
/** Weekly hours of every teacher, with this class counted as currently typed. */
const loads = $derived.by(() => {
	const map = new Map<string, number>();
	const add = (id: string, hours: number) =>
		map.set(id, (map.get(id) ?? 0) + hours);
	for (const a of board.assignments)
		if (a.group_id !== groupId) add(a.employee_id, a.weekly_hours);
	for (const r of rows)
		if (r.employee_id) add(r.employee_id, Number(r.weekly_hours) || 0);
	return map;
});
const listedTeachers = $derived.by(() => {
	const needle = search.trim().toLowerCase();
	return board.teachers.filter((t) =>
		needle ? t.name.toLowerCase().includes(needle) : loads.has(t.id),
	);
});
const split = (row: AssignmentDraft) =>
	row.group_label !== "" ||
	(row.subject_id !== "" &&
		rows.filter((r) => r.subject_id === row.subject_id).length > 1);

function change(next: AssignmentDraft[]) {
	rows = next;
	dirty = true;
	error = null;
	onDirty(true);
}
const memberCount = (id: string | null) =>
	saved.find((a) => a.id === id)?.member_count ?? 0;
function divide(row: AssignmentDraft) {
	if (dirty || !row.id) {
		error = `Simpan ${group?.name ?? "kelas ini"} dulu, lalu bagi siswanya.`;
		return;
	}
	dividing = row.id;
}
const patch = (rowKey: string, value: Partial<AssignmentDraft>) =>
	change(rows.map((r) => (r.key === rowKey ? { ...r, ...value } : r)));

function setSubject(row: AssignmentDraft, subjectId: string) {
	const subject = board.subjects.find((s) => s.id === subjectId);
	// Another subject is another assignment, so the old one ends instead of being renamed.
	patch(row.key, {
		id:
			saved.find((a) => a.id === row.key && a.subject_id === subjectId)?.id ??
			null,
		subject_id: subjectId,
		weekly_hours: row.subject_id
			? row.weekly_hours
			: subject?.weekly_hours || 2,
	});
}
const draftFor = (subjectId: string, hours: number): AssignmentDraft => ({
	key: key(),
	id: null,
	subject_id: subjectId,
	employee_id: "",
	weekly_hours: hours,
	group_label: "",
});

function copyClass() {
	const source = board.assignments.filter((a) => a.group_id === copyFrom);
	const added = source
		.filter((a) => !rows.some((r) => r.subject_id === a.subject_id))
		.map((a) => ({
			...draftFor(a.subject_id, a.weekly_hours),
			employee_id: a.employee_id,
			group_label: a.group_label ?? "",
		}));
	copyOpen = false;
	if (added.length) change([...rows, ...added]);
}

async function save() {
	const problem = draftProblem(rows);
	if (problem) {
		error = problem;
		return;
	}
	const dropped = saved.filter((a) => !rows.some((r) => r.id === a.id));
	const affected = board.entries.filter((e) =>
		dropped.some((a) => belongsTo(e, a)),
	).length;
	if (
		affected > 0 &&
		!(await confirmDialog({
			title: "Hapus jadwalnya juga?",
			message: `${dropped.map((a) => a.subject).join(", ")} tidak lagi diajarkan di ${group?.name}. ${affected} jam yang sudah dijadwalkan ikut dihapus.`,
			confirmLabel: "Simpan dan hapus jadwal",
		}))
	)
		return;
	saving = true;
	error = null;
	try {
		const res = await session.client.apiWrite<{ removed_entries: number }>(
			`/academic/timetable/groups/${encodeURIComponent(groupId)}/assignments`,
			{
				method: "PUT",
				body: JSON.stringify({
					items: rows.map((r) => ({
						id: r.id ?? undefined,
						subject_id: r.subject_id,
						employee_id: r.employee_id,
						weekly_hours: r.weekly_hours,
						group_label: r.group_label.trim() || undefined,
					})),
				}),
			},
		);
		const removed = res.data.removed_entries;
		await onSaved(
			`Guru dan jam mengajar ${group?.name} tersimpan.${removed ? ` ${removed} jadwal dihapus.` : ""}`,
		);
	} catch (e) {
		error = e instanceof Error ? e.message : "Jam mengajar gagal disimpan.";
	} finally {
		saving = false;
	}
}

const presentOn = (teacherId: string, day: number) => {
	const own = board.teacher_days[teacherId];
	return !own?.length || own.includes(day);
};
async function toggleDay(teacherId: string, day: number) {
	const current = board.school_days.filter((d) => presentOn(teacherId, d));
	const next = current.includes(day)
		? current.filter((d) => d !== day)
		: [...current, day].sort();
	if (next.length === 0) {
		daysError = "Guru harus hadir minimal satu hari.";
		return;
	}
	const stored = next.length === board.school_days.length ? [] : next;
	savingDays = teacherId;
	daysError = null;
	try {
		await session.client.apiWrite(
			`/academic/timetable/teachers/${encodeURIComponent(teacherId)}/days`,
			{ method: "PUT", body: JSON.stringify({ days: stored }) },
		);
		onDays(teacherId, stored);
	} catch (e) {
		daysError = e instanceof Error ? e.message : "Hari hadir gagal disimpan.";
	} finally {
		savingDays = null;
	}
}

/** Leaving the field saves it; an empty one asks the server for the next free number. */
async function saveCode(teacherId: string, input: HTMLInputElement) {
	const current = board.teacher_codes[teacherId] ?? "";
	const code = input.value.trim().toUpperCase();
	if (code === current) {
		input.value = current;
		return;
	}
	savingCode = teacherId;
	daysError = null;
	try {
		const res = await session.client.apiWrite<string>(
			`/academic/timetable/teachers/${encodeURIComponent(teacherId)}/code`,
			{ method: "PUT", body: JSON.stringify({ code }) },
		);
		onCode(teacherId, res.data);
		input.value = res.data;
	} catch (e) {
		input.value = current;
		daysError = e instanceof Error ? e.message : "Kode guru gagal disimpan.";
	} finally {
		savingCode = null;
	}
}
</script>

{#if board.groups.length === 0}
	<EmptyState icon="users" title="Belum ada kelas" description="Buat rombel untuk semester ini dulu, lalu atur gurunya di sini." />
{:else}
	<section class="rounded-lg border border-slate-200 bg-white">
		<div class="flex flex-wrap items-center gap-3 border-b border-slate-200 p-4">
			<ClassPicker groups={board.groups} value={groupId} onChange={(id) => void onGroup(id)} />
			<p class="text-sm text-slate-600 sm:ml-auto">
				<strong class="font-semibold text-slate-900 tabular-nums">{total}</strong> jam per pekan{#if capacity}, tersedia
				<strong class="font-semibold text-slate-900 tabular-nums">{capacity}</strong>{/if}
			</p>
		</div>
		{#if capacity && total > capacity}
			<div class="px-4 pt-4"><Banner tone="warning">Jam mengajar melebihi jam pelajaran yang tersedia. {total - capacity} jam tidak akan mendapat tempat.</Banner></div>
		{/if}

		<div class="p-4">
			{#if rows.length}
				<div class="hidden gap-3 pb-2 text-xs font-medium text-slate-600 sm:grid sm:grid-cols-[minmax(0,5fr)_minmax(0,6fr)_6rem_2.75rem]" aria-hidden="true">
					<span>Mata pelajaran</span><span>Guru</span><span>Jam/pekan</span><span></span>
				</div>
			{/if}
			<ul class="space-y-3 sm:space-y-2">
				{#each rows as row (row.key)}
					<li class="grid grid-cols-[minmax(0,1fr)_6rem_2.75rem] items-start gap-2 rounded-md border border-slate-200 p-3 sm:grid-cols-[minmax(0,5fr)_minmax(0,6fr)_6rem_2.75rem] sm:gap-3 sm:border-0 sm:p-0">
						<div class="col-span-3 space-y-2 sm:col-span-1">
							<select class={controlClass} aria-label="Mata pelajaran" disabled={!canWrite} value={row.subject_id} onchange={(e) => setSubject(row, e.currentTarget.value)}>
								<option value="" disabled>Pilih mata pelajaran</option>
								{#each board.subjects as subject (subject.id)}<option value={subject.id}>{subject.name}</option>{/each}
								{#if row.subject_id && !board.subjects.some((s) => s.id === row.subject_id)}
									<option value={row.subject_id}>{saved.find((a) => a.subject_id === row.subject_id)?.subject ?? "Mapel nonaktif"}</option>
								{/if}
							</select>
							{#if split(row)}
								<input class={controlClass} aria-label="Nama kelompok" maxlength="60" disabled={!canWrite} placeholder="Nama kelompok, mis. Putra" value={row.group_label} oninput={(e) => patch(row.key, { group_label: e.currentTarget.value })} />
								{@const members = memberCount(row.id)}
								{#if canWrite}
									<Button size="sm" variant="ghost" icon="users" onclick={() => divide(row)}>{members ? `${members} siswa, atur lagi` : "Bagi siswa"}</Button>
								{:else if members}
									<p class="text-xs text-slate-600 tabular-nums">{members} siswa</p>
								{/if}
							{/if}
						</div>
						<div class="col-span-3 sm:col-span-1">
							<select class={controlClass} aria-label="Guru" disabled={!canWrite} value={row.employee_id} onchange={(e) => patch(row.key, { employee_id: e.currentTarget.value })}>
								<option value="" disabled>Pilih guru</option>
								{#each board.teachers as teacher (teacher.id)}<option value={teacher.id}>{teacher.name}{loads.has(teacher.id) ? ` (${loads.get(teacher.id)} jam)` : ""}</option>{/each}
								{#if row.employee_id && !board.teachers.some((t) => t.id === row.employee_id)}
									<option value={row.employee_id}>{saved.find((a) => a.employee_id === row.employee_id)?.teacher ?? "Guru nonaktif"}</option>
								{/if}
							</select>
						</div>
						<span class="self-center text-sm text-slate-600 sm:hidden">Jam per pekan</span>
						<input type="number" min="1" max="60" class={controlClass} aria-label="Jam per pekan" disabled={!canWrite} value={row.weekly_hours} oninput={(e) => patch(row.key, { weekly_hours: Number(e.currentTarget.value) })} />
						{#if canWrite}
							<button type="button" class="grid size-11 cursor-pointer place-items-center rounded-md text-slate-500 hover:bg-rose-50 hover:text-rose-700" aria-label="Hapus baris" onclick={() => change(rows.filter((r) => r.key !== row.key))}><Icon name="trash" size={16} /></button>
						{/if}
					</li>
				{:else}
					<li><EmptyState compact icon="book" title="Belum ada guru untuk {group?.name}" description="Isi mapel, guru, dan jam per pekan. Bila kelas lain sudah diisi, salin saja dari sana." /></li>
				{/each}
			</ul>
			{#if error}<div class="mt-4"><Banner tone="danger">{error}</Banner></div>{/if}
		</div>

		{#if canWrite}
			<div class="flex flex-wrap items-center gap-2 border-t border-slate-200 p-4">
				<Button icon="plus" onclick={() => change([...rows, draftFor("", 2)])}>Tambah mapel</Button>
				{#if missing.length > 1}
					<Button variant="ghost" onclick={() => change([...rows, ...missing.map((s) => draftFor(s.id, s.weekly_hours || 2))])}>Masukkan {missing.length} mapel sisanya</Button>
				{/if}
				{#if copySources.length}
					<Button variant="ghost" icon="copy" onclick={() => { copyFrom = copySources[0]?.id ?? ""; copyOpen = true; }}>Salin dari kelas lain</Button>
				{/if}
				<span class="flex-1"></span>
				<Button variant="primary" icon="save" loading={saving} onclick={() => void save()}>Simpan {group?.name ?? ""}</Button>
			</div>
		{/if}
	</section>

	<section class="mt-5 rounded-lg border border-slate-200 bg-white">
		<div class="flex flex-wrap items-center gap-3 border-b border-slate-200 p-4">
			<div class="min-w-0 flex-1 basis-64">
				<h2 class="text-sm font-semibold text-slate-900">Kode dan hari hadir guru</h2>
				<p class="text-sm text-slate-600">Kode dipakai pada cetakan jadwal satu lembaga. Matikan hari saat guru tidak masuk. Keduanya langsung tersimpan.</p>
			</div>
			<input type="search" class="{controlClass} sm:w-56" aria-label="Cari guru" placeholder="Cari guru…" bind:value={search} />
		</div>
		{#if daysError}<div class="px-4 pt-4"><Banner tone="danger" onDismiss={() => (daysError = null)}>{daysError}</Banner></div>{/if}
		<ul class="divide-y divide-slate-100">
			{#each listedTeachers as teacher (teacher.id)}
				<li class="flex flex-wrap items-center gap-x-4 gap-y-2 px-4 py-2">
					<input
						class="{controlClass} w-24! text-center"
						aria-label="Kode {teacher.name}"
						placeholder="Kode"
						maxlength="8"
						autocomplete="off"
						disabled={!canWrite || savingCode === teacher.id}
						value={board.teacher_codes[teacher.id] ?? ""}
						onchange={(e) => void saveCode(teacher.id, e.currentTarget)}
					/>
					<div class="min-w-0 flex-1 basis-48">
						<p class="truncate text-sm font-medium text-slate-900">{teacher.name}</p>
						<p class="text-xs text-slate-600 tabular-nums">{loads.get(teacher.id) ?? 0} jam per pekan</p>
					</div>
					<div class="flex flex-wrap gap-1" role="group" aria-label="Hari hadir {teacher.name}">
						{#each board.school_days as day (day)}
							{@const on = presentOn(teacher.id, day)}
							<button
								type="button"
								aria-pressed={on}
								aria-label={DAY_NAMES[day - 1]}
								disabled={!canWrite || savingDays === teacher.id}
								class="min-h-11 w-11 cursor-pointer rounded-md border text-xs font-medium disabled:cursor-default {on
									? 'border-teal-200 bg-teal-50 text-teal-900'
									: 'border-slate-300 bg-white text-slate-500 line-through'}"
								onclick={() => void toggleDay(teacher.id, day)}
							>{DAY_NAMES[day - 1]?.slice(0, 3)}</button>
						{/each}
					</div>
				</li>
			{:else}
				<li class="px-4 py-6 text-center text-sm text-slate-600">{search ? "Guru tidak ditemukan." : "Guru yang sudah diberi jam mengajar tampil di sini."}</li>
			{/each}
		</ul>
	</section>

	{#if dividing}
		<GroupRoster
			row={{ id: dividing, study_group_id: groupId }}
			onClose={() => (dividing = null)}
			onDone={(message) => {
				dividing = null;
				void onSaved(message);
			}}
		/>
	{/if}

	<Dialog open={copyOpen} size="sm" title="Salin dari kelas lain" onClose={() => (copyOpen = false)}>
		<label class="block text-sm">
			<span class="mb-1 block font-medium text-slate-800">Kelas asal</span>
			<select class={controlClass} bind:value={copyFrom}>
				{#each copySources as g (g.id)}<option value={g.id}>{g.name}</option>{/each}
			</select>
		</label>
		<p class="mt-3 text-sm text-slate-600">Mapel yang belum ada di {group?.name} ditambahkan beserta guru dan jamnya. Periksa dulu, lalu simpan.</p>
		{#snippet footer()}
			<Button onclick={() => (copyOpen = false)}>Batal</Button>
			<Button variant="primary" onclick={copyClass}>Salin</Button>
		{/snippet}
	</Dialog>
{/if}
