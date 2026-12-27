<script lang="ts">
// One text field per named part of a stored object.
import type { PartDef } from "../../shared/core/types";
import { controlClass, fieldLabelTextClass } from "../../shared/ui/form/control";
import { asObject, editableText, withText } from "./structured";

const {
	id,
	value,
	parts,
	readonly = false,
	onChange,
}: {
	id: string;
	value: unknown;
	parts: PartDef[];
	readonly?: boolean;
	onChange: (value: Record<string, unknown>) => void;
} = $props();

const object = $derived(asObject(value));
</script>

<div class="space-y-3">
	{#each parts as part (part.name)}
		{@const text = editableText(object[part.name])}
		{@const fieldId = `${id}-${part.name}`}
		<div class="text-sm">
			<label for={fieldId} class={fieldLabelTextClass}>{part.label}</label>
			{#if text === null}
				<p id={fieldId} class="text-slate-600">Bagian ini diisi sistem dan tidak diubah lewat form ini.</p>
			{:else if part.rows === 1}
				<input id={fieldId} class={controlClass} value={text} placeholder={part.placeholder} maxlength={part.maxLength} {readonly} oninput={(e) => onChange(withText(object, part.name, e.currentTarget.value))} />
			{:else}
				<textarea id={fieldId} class="{controlClass} py-2" rows={part.rows ?? 3} value={text} placeholder={part.placeholder} maxlength={part.maxLength} {readonly} oninput={(e) => onChange(withText(object, part.name, e.currentTarget.value))}></textarea>
			{/if}
			{#if part.hint}<p class="mt-1 text-xs text-slate-600">{part.hint}</p>{/if}
		</div>
	{/each}
</div>
