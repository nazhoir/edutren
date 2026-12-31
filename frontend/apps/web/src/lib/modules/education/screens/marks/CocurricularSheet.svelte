<script lang="ts">
// Cocurricular achievement of a class: one theme, one dimension, every student. Only the classes
// this account coordinates can be chosen.
import { onDestroy, onMount } from "svelte";
import { session } from "#lib";
import { enumLabel } from "../../../../shared/core/labels";
import { SCHEMA } from "../../../../shared/schema/schema";
import {
	controlClass,
	fieldLabelTextClass,
} from "../../../../shared/ui/form/control";
import { LEVELS } from "./choices";
import MarkSheet from "./MarkSheet.svelte";

const {
	onClose,
	onDone,
}: { onClose: () => void; onDone: (message: string) => void } = $props();

const PATH = "/academic/cocurricular/sheet";
const DIMENSIONS =
	SCHEMA.rpt_cocurricular?.columns.find(({ name }) => name === "dimension")
		?.enum ?? [];

interface CoordinatedClass {
	id: string;
	name: string;
	period_name: string | null;
	current_period: boolean;
}
let classes = $state<CoordinatedClass[]>([]);
let classError = $state<string | null>(null);
let group = $state("");
let theme = $state("");
/** The theme as asked for: the sheet waits until typing stops. */
let askedTheme = $state("");
let dimension = $state("");
let themes = $state<string[]>([]);
let timer: ReturnType<typeof setTimeout> | undefined;
onDestroy(() => clearTimeout(timer));

onMount(async () => {
	try {
		classes = await session.client.api<CoordinatedClass[]>(
			"/academic/cocurricular/classes",
		);
		const now = classes.filter((one) => one.current_period);
		if (now.length === 1) group = now[0].id;
	} catch (e) {
		classError = e instanceof Error ? e.message : "Daftar rombel gagal dimuat.";
	}
	try {
		const { data } = await session.client.apiList<{ data: string[] }>(
			"/academic/cocurricular/themes",
		);
		themes = data;
	} catch {
		// Suggestions only; the theme can still be typed.
	}
});

const context = $derived({
	study_group_id: group,
	theme: askedTheme,
	dimension,
});
const source = $derived(
	group && askedTheme && dimension
		? `${PATH}?${new URLSearchParams({ study_group_id: group, theme: askedTheme, dimension })}`
		: null,
);

function askTheme(delay = 0) {
	clearTimeout(timer);
	timer = setTimeout(() => (askedTheme = theme.trim()), delay);
}
</script>

<MarkSheet
	title="Isi kokurikuler per kelas"
	{source}
	target={PATH}
	{context}
	choices={LEVELS}
	notes
	pickHint="Pilih rombel, tema, dan dimensi untuk menampilkan daftar siswa."
	emptyText="Masukkan siswa ke rombel ini dulu, lalu isi capaiannya."
	{onClose}
	{onDone}
>
	{#snippet picker(locked)}
		<div>
			<label for="sheet-group" class="{fieldLabelTextClass} text-sm">Rombel <span class="text-rose-600">*</span></label>
			<select id="sheet-group" class={controlClass} disabled={locked} aria-describedby={classError ? "sheet-group-error" : undefined} bind:value={group}>
				<option value="" disabled>Pilih rombel yang Anda koordinir</option>
				{#each classes as one (one.id)}<option value={one.id}>{one.name}{one.period_name ? `, ${one.period_name}` : ""}</option>{/each}
			</select>
			{#if classError}<p id="sheet-group-error" class="mt-1 text-xs font-medium text-rose-700">{classError}</p>{/if}
		</div>
		<div>
			<label for="sheet-dimension" class="{fieldLabelTextClass} text-sm">Dimensi <span class="text-rose-600">*</span></label>
			<select id="sheet-dimension" class={controlClass} disabled={locked} bind:value={dimension}>
				<option value="" disabled>Pilih dimensi</option>
				{#each DIMENSIONS as value (value)}<option {value}>{enumLabel(value)}</option>{/each}
			</select>
		</div>
		<div class="sm:col-span-2">
			<label for="sheet-theme" class="{fieldLabelTextClass} text-sm">Tema projek <span class="text-rose-600">*</span></label>
			<input
				id="sheet-theme"
				class={controlClass}
				list="sheet-themes"
				maxlength="200"
				placeholder="Contoh: Gaya hidup berkelanjutan"
				readonly={locked}
				bind:value={theme}
				oninput={() => askTheme(600)}
				onchange={() => askTheme()}
			/>
			<datalist id="sheet-themes">{#each themes as value (value)}<option {value}></option>{/each}</datalist>
		</div>
	{/snippet}
</MarkSheet>
