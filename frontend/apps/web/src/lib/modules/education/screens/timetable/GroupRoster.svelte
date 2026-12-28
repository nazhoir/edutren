<script lang="ts">
// Divides the students of one class over the teachers of one subject, all groups at once.
import { ErrorState, LoadingState } from "@edutren/ui";
import { onMount } from "svelte";
import { session } from "#lib";
import { controlClass } from "../../../../shared/ui/form/control";
import {
	Banner,
	Button,
	confirmDialog,
	Dialog,
	EmptyState,
} from "../../../../shared/ui/index";
import type { ActionPanelProps } from "../../../../app/actions";
import { viewHref } from "../../../../app/viewSlugs";
import { emptyGroups, groupName, type Roster } from "./roster";

/** `row` is any teaching assignment of the class and subject; its siblings load along. */
const { row, onClose, onDone }: ActionPanelProps = $props();

let roster = $state<Roster | null>(null);
let error = $state<string | null>(null);
let saving = $state(false);
let search = $state("");
/** Student id to assignment id; a student without an entry is in no group. */
let placed = $state<Record<string, string>>({});
let pristine = "";

const path = $derived(
	`/academic/teaching-assignments/${encodeURIComponent(String(row.id))}/roster`,
);
const groups = $derived(roster?.groups ?? []);
const students = $derived(roster?.students ?? []);
const single = $derived(groups.length === 1);
const shown = $derived.by(() => {
	const needle = search.trim().toLowerCase();
	return needle
		? students.filter((s) =>
				`${s.full_name} ${s.nis ?? ""}`.toLowerCase().includes(needle),
			)
		: students;
});
const waiting = $derived(shown.filter((s) => !placed[s.student_id]));
const unplaced = $derived(students.filter((s) => !placed[s.student_id]).length);
const countOf = (id: string) =>
	students.filter((s) => placed[s.student_id] === id).length;
const empty = $derived(emptyGroups(groups, placed));
const snapshot = () => JSON.stringify(Object.entries(placed).sort());

async function load() {
	error = null;
	try {
		const { data } = await session.client.apiList<{ data: Roster }>(path);
		placed = Object.fromEntries(
			data.students.flatMap((s) =>
				s.assignment_id ? [[s.student_id, s.assignment_id]] : [],
			),
		);
		pristine = snapshot();
		roster = data;
	} catch (e) {
		error = e instanceof Error ? e.message : "Daftar siswa gagal dimuat.";
	}
}
onMount(() => void load());

function toggle(studentId: string, groupId: string) {
	const { [studentId]: current, ...rest } = placed;
	placed = current === groupId ? rest : { ...rest, [studentId]: groupId };
	error = null;
}
function fill(groupId: string) {
	placed = {
		...placed,
		...Object.fromEntries(waiting.map((s) => [s.student_id, groupId])),
	};
	error = null;
}

async function close() {
	if (saving) return;
	if (
		roster &&
		snapshot() !== pristine &&
		!(await confirmDialog({
			title: "Buang perubahan?",
			message: "Pembagian siswa belum disimpan.",
			confirmLabel: "Buang perubahan",
			cancelLabel: "Lanjut membagi",
		}))
	)
		return;
	onClose();
}

async function save() {
	saving = true;
	error = null;
	try {
		await session.client.apiWrite(path, {
			method: "PUT",
			body: JSON.stringify({
				placements: Object.entries(placed).map(
					([student_id, assignment_id]) => ({
						student_id,
						assignment_id,
					}),
				),
			}),
		});
		onDone(`Siswa ${roster?.subject} di ${roster?.class_name} sudah dibagi.`);
	} catch (e) {
		error = e instanceof Error ? e.message : "Pembagian siswa gagal disimpan.";
	} finally {
		saving = false;
	}
}
</script>

<Dialog
	open
	size="lg"
	title={roster ? `Bagi siswa ${roster.class_name}` : "Bagi siswa"}
	description={roster?.subject}
	onClose={() => void close()}
>
	{#if !roster}
		{#if error}
			<ErrorState message={error} onRetry={() => void load()} />
		{:else}
			<LoadingState label="Memuat daftar siswa…" />
		{/if}
	{:else if students.length === 0}
		<EmptyState compact icon="users" title="Belum ada siswa di {roster.class_name}" description="Masukkan siswa ke rombel ini dulu, lalu bagi di sini.">
			<Button href="{viewHref("academic", "rombel")}/{row.study_group_id}">Buka rombel</Button>
		</EmptyState>
	{:else}
		{#if error}<div class="mb-4"><Banner tone="danger">{error}</Banner></div>{/if}
		<p class="text-sm text-slate-700">
			{#if single}
				Pilih siswa yang ikut kelompok ini. Biarkan kosong bila seluruh kelas ikut.
			{:else}
				Tekan nama kelompok di samping siswa. Kelompok yang siswanya sudah dibagi boleh belajar pada jam yang sama.
			{/if}
		</p>
		<dl class="mt-3 flex flex-wrap gap-x-6 gap-y-2 text-sm">
			{#each groups as g (g.assignment_id)}
				<div>
					<dt class="text-slate-600">{groupName(g)}{g.label && g.teacher ? `, ${g.teacher}` : ""}</dt>
					<dd class="font-semibold text-slate-900 tabular-nums">{countOf(g.assignment_id)} siswa</dd>
				</div>
			{/each}
			<div>
				<dt class="text-slate-600">{single ? "Tidak ikut" : "Belum dibagi"}</dt>
				<dd class="font-semibold text-slate-900 tabular-nums">{unplaced} siswa</dd>
			</div>
		</dl>
		{#if empty.length}
			<div class="mt-3"><Banner tone="warning">{empty.map(groupName).join(" dan ")} belum punya siswa, jadi masih dianggap seluruh kelas.</Banner></div>
		{/if}
		<div class="mt-4 flex flex-wrap items-center gap-2 border-t border-slate-200 pt-4">
			<input type="search" class="{controlClass} sm:w-52" aria-label="Cari siswa" placeholder="Cari siswa…" bind:value={search} />
			{#if waiting.length}
				{#each groups as g (g.assignment_id)}
					<Button variant="ghost" onclick={() => fill(g.assignment_id)}>{single ? "Pilih semua" : `Sisanya ke ${groupName(g)}`}</Button>
				{/each}
			{/if}
			{#if Object.keys(placed).length}
				<Button variant="ghost" onclick={() => (placed = {})}>Kosongkan</Button>
			{/if}
		</div>
		<ul class="mt-2 divide-y divide-slate-100">
			{#each shown as student (student.student_id)}
				<li class="flex flex-wrap items-center gap-x-4 gap-y-2 py-2">
					<div class="min-w-0 flex-1 basis-40">
						<p class="text-sm font-medium break-words text-slate-900">{student.full_name}</p>
						{#if student.nis}<p class="text-xs text-slate-600 tabular-nums">{student.nis}</p>{/if}
					</div>
					<div class="flex flex-wrap gap-1" role="group" aria-label="Kelompok {student.full_name}">
						{#each groups as g (g.assignment_id)}
							{@const on = placed[student.student_id] === g.assignment_id}
							<button
								type="button"
								aria-pressed={on}
								class="min-h-11 min-w-11 cursor-pointer rounded-md border px-3 text-sm font-medium {on
									? 'border-teal-700 bg-teal-50 text-teal-900'
									: 'border-slate-300 bg-white text-slate-700 hover:bg-slate-50'}"
								onclick={() => toggle(student.student_id, g.assignment_id)}
							>{single ? "Ikut" : groupName(g)}</button>
						{/each}
					</div>
				</li>
			{:else}
				<li class="py-6 text-center text-sm text-slate-600">Siswa tidak ditemukan.</li>
			{/each}
		</ul>
	{/if}
	{#snippet footer()}
		<Button onclick={() => void close()} disabled={saving}>Batal</Button>
		<Button variant="primary" icon="save" loading={saving} disabled={!students.length} onclick={() => void save()}>Simpan pembagian</Button>
	{/snippet}
</Dialog>
