<script lang="ts">
// Role picker by name, with room for a role the list does not have.
import { untrack } from "svelte";
import {
	functionalRoleCode,
	functionalRoleLabel,
	knownRole,
	ROLE_HINT,
	ROLE_NAME_LIMIT,
	roleFits,
	roleGroupsFor,
} from "../../shared/core/functionalRoles";
import { controlClass, fieldLabelTextClass } from "../../shared/ui/form/control";

let {
	value = $bindable(),
	disabled = false,
	gtkType = "",
}: {
	value: string;
	disabled?: boolean;
	/** `GURU` or `TENDIK`: only roles of that kind are offered. */
	gtkType?: string;
} = $props();

const uid = $props.id();
const OTHER = "__other";
let other = $state(false);
let typed = $state("");
const known = $derived(value && !other ? knownRole(value) : undefined);
const choice = $derived(known ? known.value : other || value ? OTHER : "");

// A value set from outside (a loaded or cancelled record) replaces what was typed here.
$effect(() => {
	const stored = value;
	untrack(() => {
		if (functionalRoleCode(typed) === stored) return;
		other = false;
		typed = stored && !knownRole(stored) ? functionalRoleLabel(stored) : "";
	});
});

// Another GTK type drops a role it does not have; a stored record keeps its role until then.
let lastType = untrack(() => gtkType);
$effect(() => {
	const type = gtkType;
	untrack(() => {
		if (type !== lastType && lastType && !roleFits(value, type)) value = "";
		lastType = type;
	});
});
/** A stored role outside the offered groups stays visible. */
const stray = $derived(known && !roleFits(known.value, gtkType) ? known : null);

function pick(next: string) {
	other = next === OTHER;
	typed = "";
	value = other ? "" : next;
}
</script>

<div class="text-sm">
	<label for="{uid}-role" class={fieldLabelTextClass}>Peran fungsional</label>
	<select id="{uid}-role" class={controlClass} value={choice} {disabled} aria-describedby="{uid}-hint" onchange={(e) => pick(e.currentTarget.value)}>
		<option value="">Belum ditetapkan</option>
		{#if stray}<option value={stray.value}>{stray.label}</option>{/if}
		{#each roleGroupsFor(gtkType) as group (group.title)}
			<optgroup label={group.title}>
				{#each group.roles as role (role.value)}<option value={role.value}>{role.label}</option>{/each}
			</optgroup>
		{/each}
		<option value={OTHER}>Peran lain…</option>
	</select>
	<p id="{uid}-hint" class="mt-1 text-xs text-slate-500">{ROLE_HINT}</p>
	{#if choice === OTHER}
		<label for="{uid}-name" class="mt-2 mb-1 block font-medium text-slate-800">Nama peran</label>
		<input id="{uid}-name" class={controlClass} maxlength={ROLE_NAME_LIMIT} placeholder="Mis. Pelatih hadrah" bind:value={typed} {disabled} oninput={() => (value = functionalRoleCode(typed))} />
	{/if}
</div>
