<script lang="ts">
	import type { FieldDef } from "../../core/types";
	import FieldInput from "./FieldInput.svelte";

	interface Props {
		sections: { title: string; description?: string; fields: FieldDef[] }[];
		values: Record<string, unknown>;
		errors: Record<string, string>;
		onChange: (name: string, value: unknown) => void;
		idPrefix?: string;
	}

	const { sections, values, errors, onChange, idPrefix = "f" }: Props = $props();
</script>

<div class="space-y-5">
	{#each sections as section}
		<section class="rounded-lg border border-slate-200 bg-white p-4 sm:p-5">
			<h2 class="text-sm font-semibold text-slate-900">{section.title}</h2>
			{#if section.description}<p class="mt-0.5 text-sm text-slate-600">{section.description}</p>{/if}
			<div class="mt-4 grid gap-4 sm:grid-cols-2">
				{#each section.fields as field (field.name)}
					<FieldInput {field} value={values[field.name]} error={errors[field.name]} onChange={(v) => onChange(field.name, v)} context={values} {idPrefix} />
				{/each}
			</div>
		</section>
	{/each}
</div>
