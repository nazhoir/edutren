<script lang="ts">
// One list, one mark per student, one save: report extras of a class or attendance of a meeting.
import { ErrorState, LoadingState } from "@edutren/ui";
import { type Snippet, tick } from "svelte";
import { SvelteSet } from "svelte/reactivity";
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
import {
	type Choice,
	changesOf,
	type Entries,
	entriesOf,
	fillEmpty,
	filled,
	type Sheet,
	spoken,
} from "./marks";

const {
	title,
	source,
	target,
	context = {},
	choices,
	notes = false,
	person = "siswa",
	emptyText,
	picker,
	pickHint = "",
	onClose,
	onDone,
}: {
	title: string;
	/** Address the sheet is read from; `null` until the picker above it is complete. */
	source: string | null;
	/** Address the changes are sent to. */
	target: string;
	/** Sent along with the changes: which class, theme, activity. */
	context?: Record<string, unknown>;
	choices: Choice[];
	/** Offer a note next to each mark. */
	notes?: boolean;
	/** Who is on the list. */
	person?: string;
	emptyText: string;
	/** Fields that choose the sheet. With them the dialog stays open after a save. */
	picker?: Snippet<[locked: boolean]>;
	/** What to pick first. */
	pickHint?: string;
	onClose: () => void;
	onDone: (message: string) => void;
} = $props();

const uid = $props.id();

let sheet = $state<Sheet | null>(null);
let entries = $state<Entries>({});
let loading = $state(false);
let saving = $state(false);
let error = $state<string | null>(null);
/** Said after a save while the dialog stays open, and to the list once it closes. */
let saved = $state<string | null>(null);
/** Students whose note field was opened; it stays out of the way until then. */
const noting = new SvelteSet<string>();
let seq = 0;

const changes = $derived(sheet ? changesOf(sheet, entries) : []);
const count = $derived(filled(entries));
const total = $derived(sheet?.students.length ?? 0);
const legend = $derived(choices.filter(({ short }) => short));

async function load(address: string) {
	const mine = ++seq;
	loading = true;
	error = null;
	try {
		const { data } = await session.client.apiList<{ data: Sheet }>(address);
		if (mine !== seq) return;
		sheet = data;
		entries = entriesOf(data);
		noting.clear();
	} catch (e) {
		if (mine !== seq) return;
		sheet = null;
		error = e instanceof Error ? e.message : `Daftar ${person} gagal dimuat.`;
	} finally {
		if (mine === seq) loading = false;
	}
}

$effect(() => {
	seq++;
	sheet = null;
	entries = {};
	error = null;
	loading = false;
	if (source) void load(source);
});

function set(id: string, change: Partial<Entries[string]>) {
	const entry = entries[id];
	if (!entry) return;
	entries = { ...entries, [id]: { ...entry, ...change } };
	saved = null;
	error = null;
}

async function openNote(id: string) {
	noting.add(id);
	await tick();
	document.getElementById(`${uid}-note-${id}`)?.focus();
}

async function close() {
	if (saving) return;
	if (
		changes.length &&
		!(await confirmDialog({
			title: "Buang perubahan?",
			message: `Perubahan untuk ${changes.length} ${person} belum disimpan.`,
			confirmLabel: "Buang perubahan",
			cancelLabel: "Lanjut mengisi",
		}))
	)
		return;
	if (saved) onDone(saved);
	else onClose();
}

async function save() {
	if (!sheet || !changes.length) return;
	saving = true;
	error = null;
	const message = `${sheet.title}: ${changes.length} ${person} disimpan.`;
	try {
		await session.client.apiWrite(target, {
			method: "POST",
			body: JSON.stringify({ ...context, marks: changes }),
		});
		if (picker && source) {
			await load(source);
			saved = message;
		} else onDone(message);
	} catch (e) {
		error = e instanceof Error ? e.message : "Isian gagal disimpan.";
	} finally {
		saving = false;
	}
}
</script>

<Dialog open size="lg" {title} description={picker ? undefined : sheet?.title} onClose={() => void close()}>
	{#if picker}
		<div class="grid gap-4 sm:grid-cols-2">{@render picker(changes.length > 0 || saving)}</div>
		{#if changes.length > 0}
			<p class="mt-2 text-xs text-slate-600">Simpan dulu isian ini sebelum memilih yang lain.</p>
		{/if}
	{/if}
	<div class={picker ? "mt-5 border-t border-slate-200 pt-4" : ""}>
		{#if error && sheet}<div class="mb-4"><Banner tone="danger">{error}</Banner></div>{/if}
		{#if saved}<div class="mb-4"><Banner tone="success">{saved}</Banner></div>{/if}
		{#if !source}
			<p class="py-6 text-center text-sm text-slate-600">{pickHint}</p>
		{:else if loading && !sheet}
			<LoadingState label={`Memuat daftar ${person}…`} />
		{:else if !sheet}
			<ErrorState message={error ?? `Daftar ${person} gagal dimuat.`} onRetry={() => source && void load(source)} />
		{:else if sheet.students.length === 0}
			<EmptyState compact icon="users" title={`Belum ada ${person}`} description={emptyText} />
		{:else}
			{#if legend.length}
				<dl class="mb-3 flex flex-wrap gap-x-4 gap-y-1 text-xs text-slate-600">
					{#each legend as choice (choice.value)}
						<div class="flex gap-1"><dt class="font-semibold text-slate-800">{choice.short}</dt><dd>{choice.label.toLowerCase()}</dd></div>
					{/each}
				</dl>
			{/if}
			<div class="flex flex-wrap items-center justify-between gap-x-4 gap-y-2">
				<p class="text-sm font-semibold text-slate-900 tabular-nums" aria-live="polite">{count} dari {total} {person} terisi</p>
				{#if count < total}
					<div class="flex flex-wrap items-center gap-1" role="group" aria-label="Isi semua yang masih kosong">
						<span class="w-full text-sm text-slate-700 sm:w-auto">Isi yang kosong:</span>
						{#each choices as choice (choice.value)}
							<Button variant="ghost" label={`Isi semua yang kosong dengan ${spoken(choice)}`} onclick={() => {
								entries = fillEmpty(entries, choice.value);
								saved = null;
							}}>{choice.short ?? choice.label}</Button>
						{/each}
					</div>
				{/if}
			</div>
			<ul class="mt-2 divide-y divide-slate-100 border-t border-slate-200">
				{#each sheet.students as student (student.student_id)}
					{@const entry = entries[student.student_id]}
					{@const noted = notes && !!entry?.mark && (!!entry.note || noting.has(student.student_id))}
					<li class="py-3">
						<fieldset class="flex flex-wrap items-center gap-x-4 gap-y-1">
							<legend class="sr-only">{student.full_name}</legend>
							<div class="order-1 min-w-40 flex-1" aria-hidden="true">
								<span class="block text-sm font-medium break-words text-slate-900">{student.full_name}</span>
								{#if student.nis}<span class="block text-xs text-slate-600 tabular-nums">{student.nis}</span>{/if}
							</div>
							<div class="order-3 flex w-full flex-wrap items-center gap-1.5 sm:order-2 sm:w-auto">
								{#each choices as choice (choice.value)}
									<label
										class="grid min-h-11 min-w-11 cursor-pointer place-items-center rounded-md border px-2.5 text-sm font-medium has-focus-visible:outline-2 has-focus-visible:outline-offset-2 has-focus-visible:outline-teal-700 {entry?.mark ===
										choice.value
											? 'border-teal-700 bg-teal-700 text-white'
											: 'border-slate-300 bg-white text-slate-700 hover:bg-slate-50'}"
									>
										<input
											type="radio"
											class="sr-only"
											name={`${uid}-${student.student_id}`}
											value={choice.value}
											aria-label={spoken(choice)}
											checked={entry?.mark === choice.value}
											onchange={() => set(student.student_id, { mark: choice.value })}
										/>
										<span aria-hidden="true">{choice.short ?? choice.label}</span>
									</label>
								{/each}
							</div>
							<div class="order-2 flex sm:order-3">
								{#if notes}
									<button
										type="button"
										class="grid size-11 cursor-pointer place-items-center rounded-md text-slate-600 hover:bg-slate-100 {entry?.mark && !noted ? '' : 'invisible'}"
										title="Tambah catatan"
										aria-label={`Tambah catatan untuk ${student.full_name}`}
										onclick={() => void openNote(student.student_id)}
									>
										<Icon name="message" size={17} />
									</button>
								{/if}
								<button
									type="button"
									class="grid size-11 cursor-pointer place-items-center rounded-md text-slate-600 hover:bg-slate-100 {entry?.mark ? '' : 'invisible'}"
									title="Kosongkan"
									aria-label={`Kosongkan ${student.full_name}`}
									onclick={() => set(student.student_id, { mark: null, note: "" })}
								>
									<Icon name="x" size={16} />
								</button>
							</div>
						</fieldset>
						{#if noted}
							<input
								id={`${uid}-note-${student.student_id}`}
								type="text"
								class="{controlClass} mt-2"
								aria-label={`Catatan untuk ${student.full_name}`}
								placeholder="Catatan (opsional)"
								maxlength="500"
								value={entry?.note ?? ""}
								oninput={(event) => set(student.student_id, { note: event.currentTarget.value })}
							/>
						{/if}
					</li>
				{/each}
			</ul>
		{/if}
	</div>
	{#snippet footer()}
		{#if changes.length}<p class="mr-auto w-full self-center text-sm text-slate-700 sm:w-auto" aria-live="polite">{changes.length} {person} belum disimpan</p>{/if}
		<Button onclick={() => void close()} disabled={saving}>{changes.length ? "Batal" : "Tutup"}</Button>
		<Button variant="primary" icon="save" loading={saving} disabled={!changes.length} onclick={() => void save()}>Simpan isian</Button>
	{/snippet}
</Dialog>
