<script lang="ts">
// Users type a percentage such as 4,5; the value is stored in basis points (450).
interface Props {
	id: string;
	value: unknown;
	onChange: (basisPoints: number | null) => void;
	disabled?: boolean;
	invalid?: boolean;
	describedBy?: string;
}

const {
	id,
	value,
	onChange,
	disabled = false,
	invalid = false,
	describedBy,
}: Props = $props();

const parse = (text: string): number | null => {
	const amount = Number(text.replace(",", "."));
	return text === "" || Number.isNaN(amount) ? null : Math.round(amount * 100);
};
const stored = $derived(
	value === null || value === undefined || value === "" ? null : Number(value),
);
let typed = $state("");
// A half typed number such as "4," stays as typed; only a value from outside replaces it.
$effect.pre(() => {
	if (parse(typed) !== stored)
		typed = stored === null ? "" : String(stored / 100).replace(".", ",");
});

function onInput(event: Event) {
	const input = event.currentTarget as HTMLInputElement;
	typed = input.value.replace(/[^\d.,]/g, "");
	input.value = typed;
	onChange(parse(typed));
}
</script>

<div class="flex min-h-11 items-center rounded-md border focus-within:outline-2 focus-within:outline-offset-2 focus-within:outline-teal-700 {invalid ? 'border-rose-400' : 'border-slate-300'} {disabled ? 'bg-slate-100 text-slate-700' : 'bg-white'}">
	<input {id} inputmode="decimal" autocomplete="off" class="w-full bg-transparent px-3 py-2 text-right text-sm tabular-nums outline-none" value={typed} oninput={onInput} {disabled} placeholder="0" aria-invalid={invalid ? "true" : undefined} aria-describedby={describedBy} />
	<span class="pr-3 text-sm text-slate-500" aria-hidden="true">%</span>
</div>
