<script lang="ts">
// Choices and answer key of one exam question; what it asks for follows the question type.
import { controlClass } from "../../shared/ui/form/control";
import { Button, Icon } from "../../shared/ui/index";
import { type AnswerDraft, emptyAnswers, LETTERS } from "./question";

const {
	id,
	value,
	type,
	describedBy,
	onChange,
}: {
	id: string;
	value: unknown;
	type: string;
	describedBy?: string;
	onChange: (value: AnswerDraft) => void;
} = $props();

const draft = $derived(value ? (value as AnswerDraft) : emptyAnswers());
const single = $derived(type === "SINGLE_CHOICE");
const marked = $derived(single ? draft.correct.slice(-1) : draft.correct);
const set = (next: Partial<AnswerDraft>) => onChange({ ...draft, ...next });

function mark(index: number, on: boolean) {
	set({
		correct: single
			? [index]
			: on
				? [...draft.correct, index]
				: draft.correct.filter((i) => i !== index),
	});
}
function removeOption(index: number) {
	set({
		options: draft.options.filter((_, i) => i !== index),
		correct: draft.correct
			.filter((i) => i !== index)
			.map((i) => (i > index ? i - 1 : i)),
	});
}
const setMatch = (
	index: number,
	next: Partial<AnswerDraft["matches"][number]>,
) =>
	set({
		matches: draft.matches.map((m, i) => (i === index ? { ...m, ...next } : m)),
	});
const removeClass =
	"grid size-11 shrink-0 cursor-pointer place-items-center rounded-md text-slate-600 hover:bg-rose-50 hover:text-rose-700 disabled:cursor-not-allowed disabled:opacity-40";
</script>

{#if type === "ESSAY"}
	<p class="text-sm text-slate-700">Jawaban esai dinilai guru, jadi tidak perlu kunci jawaban.</p>
{:else if type === "SHORT_ANSWER"}
	<label for={id} class="mb-1.5 block text-sm font-medium text-slate-800">Jawaban yang diterima</label>
	<textarea {id} class="{controlClass} py-2" rows="3" placeholder={"Soekarno\nBung Karno"} value={draft.accepted} aria-describedby={describedBy} oninput={(e) => set({ accepted: e.currentTarget.value })}></textarea>
	<p class="mt-1 text-xs text-slate-600">Satu jawaban per baris. Huruf besar dan kecil dianggap sama.</p>
{:else if type === "MATCHING"}
	<fieldset aria-describedby={describedBy}>
		<legend class="text-sm font-medium text-slate-800">Pasangan yang benar</legend>
		<p class="mt-0.5 mb-2 text-xs text-slate-600">Siswa melihat pasangan menurut abjad, bukan menurut urutan di sini.</p>
		<div class="space-y-2">
			{#each draft.matches as match, index (index)}
				<div class="flex items-start gap-2">
					<div class="grid min-w-0 flex-1 gap-2 sm:grid-cols-2">
						<input class={controlClass} aria-label="Pernyataan {index + 1}" placeholder="Pernyataan {index + 1}" value={match.left} oninput={(e) => setMatch(index, { left: e.currentTarget.value })} />
						<input class={controlClass} aria-label="Pasangan {index + 1}" placeholder="Pasangannya" value={match.right} oninput={(e) => setMatch(index, { right: e.currentTarget.value })} />
					</div>
					<button type="button" class={removeClass} aria-label="Hapus pasangan {index + 1}" disabled={draft.matches.length <= 2} onclick={() => set({ matches: draft.matches.filter((_, i) => i !== index) })}><Icon name="trash" size={16} /></button>
				</div>
			{/each}
		</div>
		<div class="mt-2"><Button icon="plus" disabled={draft.matches.length >= 10} onclick={() => set({ matches: [...draft.matches, { left: "", right: "" }] })}>Tambah pasangan</Button></div>
	</fieldset>
{:else}
	<fieldset aria-describedby={describedBy}>
		<legend class="text-sm font-medium text-slate-800">Pilihan jawaban</legend>
		<p class="mt-0.5 mb-2 text-xs text-slate-600">{single ? "Tandai satu jawaban yang benar." : "Tandai semua jawaban yang benar."}</p>
		<div class="space-y-2">
			{#each draft.options as option, index (index)}
				{@const letter = LETTERS[index]}
				{@const right = marked.includes(index)}
				<div class="flex items-center gap-2">
					<label class="flex min-h-11 shrink-0 cursor-pointer items-center gap-2 rounded-md border px-3 text-sm font-semibold has-focus-visible:outline-2 has-focus-visible:outline-offset-2 has-focus-visible:outline-teal-700 {right ? 'border-teal-700 bg-teal-50 text-teal-900' : 'border-slate-300 text-slate-700'}">
						<input type={single ? "radio" : "checkbox"} name="{id}-correct" class="accent-teal-700" checked={right} aria-label="{letter} jawaban benar" onchange={(e) => mark(index, e.currentTarget.checked)} />{letter}
					</label>
					<input class={controlClass} aria-label="Isi pilihan {letter}" placeholder="Isi pilihan {letter}" value={option} oninput={(e) => set({ options: draft.options.map((o, i) => (i === index ? e.currentTarget.value : o)) })} />
					<button type="button" class={removeClass} aria-label="Hapus pilihan {letter}" disabled={draft.options.length <= 2} onclick={() => removeOption(index)}><Icon name="trash" size={16} /></button>
				</div>
			{/each}
		</div>
		{#if draft.options.length < LETTERS.length}<div class="mt-2"><Button icon="plus" onclick={() => set({ options: [...draft.options, ""] })}>Tambah pilihan</Button></div>{/if}
	</fieldset>
{/if}
