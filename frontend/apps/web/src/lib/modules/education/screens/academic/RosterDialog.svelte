<script lang="ts">
// Fills one group, a class or a halaqah: tick the students who belong, save once.
import { ErrorState, LoadingState } from "@edutren/ui";
import { onMount } from "svelte";
import { SvelteSet } from "svelte/reactivity";
import { controlClass } from "../../../../shared/ui/form/control";
import {
	Banner,
	Button,
	confirmDialog,
	Dialog,
	EmptyState,
} from "../../../../shared/ui/index";
import { viewHref } from "../../../../app/viewSlugs";
import {
	type Changes,
	type ClassRoster,
	type ClassStudent,
	changesOf,
	changeText,
	listed,
	membersFirst,
	moves,
	type Show,
} from "./classMembers";

const {
	group,
	person = "siswa",
	load: read,
	save: write,
	onClose,
	onDone,
}: {
	/** What is being filled: "rombel" or "halaqah". */
	group: string;
	person?: string;
	load: () => Promise<ClassRoster>;
	save: (changes: Changes) => Promise<unknown>;
	onClose: () => void;
	onDone: (message: string) => void;
} = $props();

/** Rows drawn at once; a school easily has a thousand students. */
const PAGE = 100;

let roster = $state<ClassRoster | null>(null);
let error = $state<string | null>(null);
let saving = $state(false);
let search = $state("");
let show = $state<Show>("open");
let visible = $state(PAGE);
const chosen = new SvelteSet<string>();

const shown = $derived(roster ? listed(roster, show, search) : []);
const changes = $derived(roster ? changesOf(roster, chosen) : null);
const summary = $derived(changes ? changeText(changes) : "");
const joining = $derived(
	changes ? changes.add.length + changes.transfer.length : 0,
);
const over = $derived(roster?.quota ? chosen.size - roster.quota : 0);
const blocked = $derived(over > 0 && joining > 0);
/** Ticking everyone at once never takes students from another class. */
const fillable = $derived(
	roster
		? shown.filter(
				(s) => !chosen.has(s.student_id) && !moves(roster as ClassRoster, s),
			)
		: [],
);

async function load() {
	error = null;
	try {
		const data = await read();
		chosen.clear();
		for (const s of data.students) if (s.member) chosen.add(s.student_id);
		roster = { ...data, students: membersFirst(data.students) };
	} catch (e) {
		error = e instanceof Error ? e.message : `Daftar ${person} gagal dimuat.`;
	}
}
onMount(() => void load());

function toggle(id: string) {
	if (!chosen.delete(id)) chosen.add(id);
	error = null;
}
function fill() {
	for (const s of fillable) chosen.add(s.student_id);
	error = null;
}
function note(student: ClassStudent): string {
	if (!roster) return "";
	if (student.other_class) {
		if (!roster.homeroom) return student.other_class;
		return chosen.has(student.student_id)
			? `Pindah dari ${student.other_class}`
			: `Sekarang di ${student.other_class}`;
	}
	return student.last_class ? `Sebelumnya ${student.last_class}` : "";
}

async function close() {
	if (saving) return;
	if (
		summary &&
		!(await confirmDialog({
			title: "Buang perubahan?",
			message: `Belum disimpan: ${summary}.`,
			confirmLabel: "Buang perubahan",
			cancelLabel: "Lanjut mengatur",
		}))
	)
		return;
	onClose();
}

async function save() {
	if (!roster || !changes) return;
	saving = true;
	error = null;
	try {
		await write(changes);
		onDone(`Anggota ${roster.class_name} disimpan: ${summary}.`);
	} catch (e) {
		error = e instanceof Error ? e.message : `Anggota ${group} gagal disimpan.`;
	} finally {
		saving = false;
	}
}
</script>

<Dialog
	open
	size="lg"
	title={roster ? `Anggota ${roster.class_name}` : `Anggota ${group}`}
	onClose={() => void close()}
>
	{#if !roster}
		{#if error}
			<ErrorState message={error} onRetry={() => void load()} />
		{:else}
			<LoadingState label={`Memuat daftar ${person}…`} />
		{/if}
	{:else if roster.students.length === 0}
		<EmptyState compact icon="users" title={`Belum ada ${person} aktif`} description={`Daftarkan ${person} dulu, lalu masukkan ke ${group} di sini.`}>
			<Button href={viewHref("students", "siswa")}>Buka daftar {person}</Button>
		</EmptyState>
	{:else}
		{#if error}<div class="mb-4"><Banner tone="danger">{error}</Banner></div>{/if}
		<div class="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1">
			<p class="text-sm text-slate-700">Centang {person} yang masuk {group} ini.</p>
			<p class="text-sm font-semibold tabular-nums {over > 0 ? 'text-red-700' : 'text-slate-900'}">{roster.quota ? `${chosen.size} dari ${roster.quota}` : chosen.size} {person}</p>
		</div>
		{#if over > 0}
			<div class="mt-3"><Banner tone="warning">Lebih {over} {person} dari kuota. Kurangi {person}, atau ubah kuota {group} lewat tombol Ubah.</Banner></div>
		{/if}
		<div class="mt-3 grid gap-2 sm:grid-cols-2">
			<input
				type="search"
				class={controlClass}
				aria-label={`Cari nama, nomor induk, atau ${group}`}
				placeholder={`Cari nama, NIS, atau ${group}…`}
				bind:value={search}
				oninput={() => (visible = PAGE)}
			/>
			<select class={controlClass} aria-label="Yang ditampilkan" bind:value={show} onchange={() => (visible = PAGE)}>
				{#if roster.homeroom}<option value="open">Anggota dan yang belum punya {group}</option>{/if}
				<option value={roster.homeroom ? "all" : "open"}>Semua {person}</option>
				<option value="members">Anggota {group} ini saja</option>
			</select>
		</div>
		{#if fillable.length > 1}
			<div class="mt-2"><Button variant="ghost" onclick={fill}>Centang semua ({fillable.length})</Button></div>
		{/if}
		<ul class="mt-2 divide-y divide-slate-100 border-t border-slate-200">
			{#each shown.slice(0, visible) as student (student.student_id)}
				{@const text = note(student)}
				<li>
					<label class="flex min-h-11 cursor-pointer items-center gap-3 py-2 hover:bg-slate-50">
						<input
							type="checkbox"
							class="size-5 shrink-0 cursor-pointer accent-teal-700"
							checked={chosen.has(student.student_id)}
							onchange={() => toggle(student.student_id)}
						/>
						<span class="min-w-0 flex-1">
							<span class="block text-sm font-medium break-words text-slate-900">{student.full_name}</span>
							{#if student.nis}<span class="block text-xs text-slate-600 tabular-nums">{student.nis}</span>{/if}
						</span>
						{#if text}<span class="shrink-0 text-right text-xs text-slate-600">{text}</span>{/if}
					</label>
				</li>
			{:else}
				<li class="py-6 text-center text-sm text-slate-600">
					{search.trim() ? "Nama tidak ditemukan." : show === "members" ? "Belum ada anggota." : `Semua ${person} sudah punya ${group}.`}
				</li>
			{/each}
		</ul>
		{#if shown.length > visible}
			<div class="mt-2 text-center"><Button variant="ghost" onclick={() => (visible += PAGE)}>Tampilkan {Math.min(PAGE, shown.length - visible)} lagi</Button></div>
		{/if}
	{/if}
	{#snippet footer()}
		{#if summary}<p class="mr-auto w-full self-center text-sm text-slate-700 sm:w-auto" aria-live="polite">{summary}</p>{/if}
		<Button onclick={() => void close()} disabled={saving}>Batal</Button>
		<Button variant="primary" icon="save" loading={saving} disabled={!summary || blocked} onclick={() => void save()}>Simpan anggota</Button>
	{/snippet}
</Dialog>
