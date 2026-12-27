<script lang="ts">
// Role picker by name, with room for a role the list does not have.
import { untrack } from "svelte";
import {
	FUNCTIONAL_ROLE_GROUPS,
	functionalRoleCode,
	functionalRoleLabel,
	knownRole,
	ROLE_NAME_LIMIT,
} from "../../shared/core/functionalRoles";
import { controlClass, fieldLabelTextClass } from "../../shared/ui/form/control";

let {
	value = $bindable(),
	disabled = false,
}: { value: string; disabled?: boolean } = $props();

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

function pick(next: string) {
	other = next === OTHER;
	typed = "";
	value = other ? "" : next;
}
</script>

<div class="text-sm">
	<label for="{uid}-role" class={fieldLabelTextClass}>Peran fungsional</label>
	<select id="{uid}-role" class={controlClass} value={choice} {disabled} onchange={(e) => pick(e.currentTarget.value)}>
		<option value="">Belum ditetapkan</option>
		{#each FUNCTIONAL_ROLE_GROUPS as group (group.title)}
			<optgroup label={group.title}>
				{#each group.roles as role (role.value)}<option value={role.value}>{role.label}</option>{/each}
			</optgroup>
		{/each}
		<option value={OTHER}>Peran lain…</option>
	</select>
	{#if choice === OTHER}
		<label for="{uid}-name" class="mt-2 mb-1 block font-medium text-slate-800">Nama peran</label>
		<input id="{uid}-name" class={controlClass} maxlength={ROLE_NAME_LIMIT} placeholder="Mis. Pelatih hadrah" bind:value={typed} {disabled} oninput={() => (value = functionalRoleCode(typed))} />
	{/if}
</div>
