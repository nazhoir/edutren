<script lang="ts">
// Pengguna mengetik rupiah; nilai disimpan dalam sen (*_minor), tanpa float.
interface Props {
	id: string;
	value: unknown;
	onChange: (minor: number | null) => void;
	disabled?: boolean;
	invalid?: boolean;
	describedBy?: string;
	placeholder?: string;
}

const {
	id,
	value,
	onChange,
	disabled = false,
	invalid = false,
	describedBy,
	placeholder = "0",
}: Props = $props();
const fmt = new Intl.NumberFormat("id-ID");
const display = $derived(
	value === null || value === undefined || value === ""
		? ""
		: fmt.format(Math.floor(Number(value) / 100)),
);

function onInput(event: Event) {
	const digits = (event.currentTarget as HTMLInputElement).value.replace(
		/\D/g,
		"",
	);
	onChange(digits ? Number(digits) * 100 : null);
}
</script>

<div class="flex min-h-11 items-center rounded-md border bg-white focus-within:outline-2 focus-within:outline-offset-2 focus-within:outline-teal-700 {invalid ? 'border-rose-400' : 'border-slate-300'} {disabled ? 'bg-slate-50' : ''}">
	<span class="pl-3 text-sm text-slate-500" aria-hidden="true">Rp</span>
	<input {id} inputmode="numeric" autocomplete="off" class="w-full bg-transparent px-2 py-2 text-right text-sm tabular-nums outline-none" value={display} oninput={onInput} {disabled} {placeholder} aria-invalid={invalid ? "true" : undefined} aria-describedby={describedBy} />
</div>
