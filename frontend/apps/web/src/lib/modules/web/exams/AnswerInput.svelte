<script lang="ts">
// Where the student answers one question; what it looks like follows the question type.
import { controlClass } from "../../../shared/ui/form/control";
import {
	answered,
	choicesOf,
	letterOf,
	pairsOf,
	type Question,
	toggleChoice,
} from "./exam";

const {
	question,
	number,
	value,
	disabled = false,
	onChange,
}: {
	question: Question;
	number: number;
	value: unknown;
	disabled?: boolean;
	onChange: (value: unknown) => void;
} = $props();

/** Fits the server's limit even for text in Arabic script. */
const MAX_ESSAY = 19_000;

const several = $derived(question.question_type === "MULTIPLE_CHOICE");
const pairs = $derived(pairsOf(question.options));
const matched = $derived((value ?? {}) as Record<string, string>);
const picked = (letter: string) =>
	several ? Array.isArray(value) && value.includes(letter) : value === letter;
</script>

{#if question.question_type === "ESSAY"}
	<label class="block text-sm font-medium text-slate-800">
		<span class="mb-1 block">Jawaban Anda</span>
		<textarea class="{controlClass} min-h-48 py-2 text-base leading-relaxed" rows="8" maxlength={MAX_ESSAY} {disabled} value={typeof value === "string" ? value : ""} oninput={(e) => onChange(e.currentTarget.value)}></textarea>
	</label>
{:else if question.question_type === "SHORT_ANSWER"}
	<label class="block text-sm font-medium text-slate-800">
		<span class="mb-1 block">Jawaban singkat</span>
		<input class="{controlClass} text-base" autocomplete="off" maxlength="300" {disabled} value={typeof value === "string" ? value : ""} oninput={(e) => onChange(e.currentTarget.value)} />
	</label>
{:else if question.question_type === "MATCHING"}
	<fieldset {disabled}>
		<legend class="mb-2 text-sm font-medium text-slate-800">Pilih pasangan untuk setiap pernyataan</legend>
		<ul class="space-y-3">
			{#each pairs.left as statement, index (index)}
				{@const key = String(index + 1)}
				<li>
					<label class="grid gap-2 sm:grid-cols-2 sm:items-center">
						<span class="text-base text-slate-900">{key}. {statement}</span>
						<select class="{controlClass} cursor-pointer text-base" value={matched[key] ?? ""} onchange={(e) => onChange({ ...matched, [key]: e.currentTarget.value })}>
							<option value="">Pilih pasangan</option>
							{#each pairs.right as option, place (place)}<option value={letterOf(place)}>{option}</option>{/each}
						</select>
					</label>
				</li>
			{/each}
		</ul>
	</fieldset>
{:else}
	<fieldset {disabled}>
		<legend class="mb-2 text-sm font-medium text-slate-800">{several ? "Pilih semua jawaban yang benar" : "Pilih satu jawaban"}</legend>
		<div class="space-y-2">
			{#each choicesOf(question.options) as option, index (index)}
				{@const letter = letterOf(index)}
				{@const on = picked(letter)}
				<label class="flex min-h-12 cursor-pointer items-start gap-3 rounded-md border px-3 py-3 text-base has-focus-visible:outline-2 has-focus-visible:outline-offset-2 has-focus-visible:outline-teal-700 {on ? 'border-teal-700 bg-teal-50 text-teal-950' : 'border-slate-300 bg-white text-slate-900 hover:bg-slate-50'}">
					<input
						type={several ? "checkbox" : "radio"}
						name="answer-{question.id}"
						class="mt-1 size-4 shrink-0 accent-teal-700"
						checked={on}
						onchange={(e) => onChange(several ? toggleChoice(value, letter, e.currentTarget.checked) : letter)}
					/>
					<span class="font-semibold">{letter}.</span>
					<span class="min-w-0 break-words">{option}</span>
				</label>
			{/each}
		</div>
	</fieldset>
{/if}

{#if answered(value) && !disabled}
	<button type="button" class="mt-3 min-h-11 cursor-pointer rounded-md px-2 text-sm font-medium text-slate-700 underline underline-offset-4 hover:text-slate-900" onclick={() => onChange(null)} aria-label="Hapus jawaban soal {number}">Hapus jawaban</button>
{/if}
