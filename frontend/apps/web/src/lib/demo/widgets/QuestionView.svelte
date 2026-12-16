<script lang="ts">
	// Tampilan soal seperti dilihat peserta (5 tipe). Mode interaktif untuk ruang ujian.
	import type { Row } from "../core/types";

	interface Props {
		question: Row;
		number: number;
		answer?: string;
		onAnswer?: (value: string) => void;
		showKey?: boolean;
	}

	const { question, number, answer = "", onAnswer, showKey = false }: Props = $props();
	const options = $derived(Array.isArray(question.options) ? (question.options as string[]) : []);
	const letters = ["A", "B", "C", "D", "E"];
	const type = $derived(String(question.question_type));
	const selected = $derived(answer.split(",").filter(Boolean));

	function toggle(letter: string) {
		if (!onAnswer) return;
		if (type === "MULTIPLE_CHOICE") onAnswer((selected.includes(letter) ? selected.filter((x) => x !== letter) : [...selected, letter]).sort().join(","));
		else onAnswer(letter);
	}
</script>

<fieldset class="space-y-3">
	<legend class="text-sm font-medium text-slate-900"><span class="mr-1 text-slate-500">{number}.</span>{question.prompt}</legend>
	{#if question.media_key}<div class="grid h-28 place-items-center rounded bg-slate-100 text-xs text-slate-500">[gambar: {question.media_key}]</div>{/if}
	{#if type === "SINGLE_CHOICE" || type === "MULTIPLE_CHOICE"}
		<p class="text-xs text-slate-500">{type === "MULTIPLE_CHOICE" ? "Pilih semua jawaban yang benar." : "Pilih satu jawaban."}</p>
		<div class="space-y-2">
			{#each options as opt, i}
				{@const letter = letters[i] ?? String(i)}
				{@const isKey = showKey && String(question.answer_key).split(",").includes(letter)}
				<label class="flex min-h-11 cursor-pointer items-center gap-3 rounded-md border px-3 text-sm {selected.includes(letter) ? 'border-teal-600 bg-teal-50' : isKey ? 'border-emerald-400 bg-emerald-50' : 'border-slate-300 bg-white'}">
					<input type={type === "MULTIPLE_CHOICE" ? "checkbox" : "radio"} name="q-{question.id}" class="accent-teal-700" checked={selected.includes(letter)} disabled={!onAnswer} onchange={() => toggle(letter)} />
					<span class="font-semibold">{letter}.</span> {opt}
					{#if isKey}<span class="ml-auto text-xs font-medium text-emerald-700">Kunci</span>{/if}
				</label>
			{/each}
		</div>
	{:else if type === "MATCHING"}
		<p class="text-xs text-slate-500">Pasangkan dengan format 1-a,2-b.</p>
		<ul class="list-inside list-decimal text-sm text-slate-700">{#each options as o}<li>{o}</li>{/each}</ul>
		<input class="min-h-11 w-full rounded-md border border-slate-300 px-3 text-sm" value={answer} disabled={!onAnswer} aria-label="Jawaban menjodohkan" oninput={(e) => onAnswer?.((e.currentTarget as HTMLInputElement).value)} />
	{:else if type === "SHORT_ANSWER"}
		<input class="min-h-11 w-full rounded-md border border-slate-300 px-3 text-sm" value={answer} disabled={!onAnswer} placeholder="Jawaban singkat" aria-label="Jawaban singkat" oninput={(e) => onAnswer?.((e.currentTarget as HTMLInputElement).value)} />
	{:else}
		<textarea rows="5" class="w-full rounded-md border border-slate-300 px-3 py-2 text-sm" value={answer} disabled={!onAnswer} placeholder="Tulis jawaban uraian" aria-label="Jawaban esai" oninput={(e) => onAnswer?.((e.currentTarget as HTMLTextAreaElement).value)}></textarea>
		<p class="text-xs text-slate-500">Esai dinilai guru setelah ujian ditutup.</p>
	{/if}
	{#if showKey && type !== "SINGLE_CHOICE" && type !== "MULTIPLE_CHOICE"}<p class="text-xs text-emerald-700">Kunci: {question.answer_key || "(dinilai manual)"}</p>{/if}
</fieldset>
