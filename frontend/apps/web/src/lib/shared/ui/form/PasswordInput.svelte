<script lang="ts">
// A password field with a button that shows what was typed.
import Icon from "../Icon.svelte";
import { controlClass } from "./control";

interface Props {
	value: string;
	id?: string;
	label: string;
	autocomplete?: "current-password" | "new-password";
	invalid?: boolean;
	describedby?: string;
}

let {
	value = $bindable(),
	id,
	label,
	autocomplete = "new-password",
	invalid = false,
	describedby,
}: Props = $props();

const uid = $props.id();
const inputId = $derived(id ?? uid);
let show = $state(false);
</script>

<div class="text-sm">
	<label for={inputId} class="mb-1 block font-medium text-slate-800">{label}</label>
	<div class="flex">
		<input
			id={inputId}
			type={show ? "text" : "password"}
			{autocomplete}
			bind:value
			required
			aria-invalid={invalid ? "true" : undefined}
			aria-describedby={describedby}
			class={controlClass.replace("rounded-md", "rounded-l-md")}
		/>
		<button
			type="button"
			class="grid w-11 shrink-0 place-items-center rounded-r-md border border-l-0 border-slate-300 text-slate-600 hover:bg-slate-50"
			aria-label={show ? "Sembunyikan kata sandi" : "Tampilkan kata sandi"}
			aria-pressed={show}
			onclick={() => (show = !show)}
		>
			<Icon name={show ? "eye-off" : "eye"} size={17} />
		</button>
	</div>
</div>
