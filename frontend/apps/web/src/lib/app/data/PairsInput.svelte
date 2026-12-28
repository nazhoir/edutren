<script lang="ts">
// Rows of a name and its value, for results whose names differ per form.
import { controlClass } from "../../shared/ui/form/control";
import { Button, Icon } from "../../shared/ui/index";
import { objectText, type Pair, toPairs } from "./structured";

const {
	id,
	value,
	readonly = false,
	onChange,
}: {
	id: string;
	value: unknown;
	readonly?: boolean;
	onChange: (value: Pair[]) => void;
} = $props();

const stored = $derived(toPairs(value));
const pairs = $derived<Pair[]>(
	stored.length || readonly ? stored : [{ label: "", value: "" }],
);
const change = (index: number, next: Partial<Pair>) =>
	onChange(pairs.map((pair, i) => (i === index ? { ...pair, ...next } : pair)));
</script>

<div class="space-y-2">
	{#each pairs as pair, index (index)}
		<div class="grid grid-cols-[minmax(0,1fr)_2.75rem] gap-2 sm:grid-cols-[minmax(0,2fr)_minmax(0,3fr)_2.75rem]">
			<input id="{id}-{index}" class={controlClass} aria-label="Nama hasil {index + 1}" placeholder="Mis. Minat sosial" value={pair.label} {readonly} oninput={(e) => change(index, { label: e.currentTarget.value })} />
			{#if pair.kept === undefined}
				<input class="{controlClass} col-start-1 sm:col-start-auto" aria-label="Isi hasil {index + 1}" placeholder="Mis. 80 atau Tinggi" value={pair.value} {readonly} oninput={(e) => change(index, { value: e.currentTarget.value })} />
			{:else}
				<p class="col-start-1 self-center text-sm text-slate-700 sm:col-start-auto">{objectText(pair.kept)}</p>
			{/if}
			{#if !readonly}
				<button type="button" class="col-start-2 row-start-1 grid size-11 cursor-pointer place-items-center rounded-md text-slate-600 hover:bg-rose-50 hover:text-rose-700 sm:col-start-3" aria-label="Hapus baris {index + 1}" onclick={() => onChange(pairs.filter((_, i) => i !== index))}>
					<Icon name="trash" size={16} />
				</button>
			{/if}
		</div>
	{/each}
	{#if !readonly}<Button icon="plus" onclick={() => onChange([...pairs, { label: "", value: "" }])}>Tambah baris</Button>{/if}
</div>
