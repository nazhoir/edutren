<script lang="ts">
	import type { ContextMembership } from "@edutren/api-client";

	interface Props {
		activeContext?: ContextMembership | null;
		contexts: ContextMembership[];
		onSwitch: (membershipId: string) => void;
		/** Label peran yang enak dibaca; kode mentah dipakai bila tidak ada padanannya. */
		roleLabels?: Record<string, string>;
	}

	const { activeContext = null, contexts, onSwitch, roleLabels = {} }: Props = $props();

	function handleChange(event: Event) {
		const target = event.currentTarget as HTMLSelectElement;
		if (target.value) {
			onSwitch(target.value);
		}
	}
</script>

{#if contexts.length > 0}
	<div class="flex min-w-0 items-center gap-2">
		<label for="context-switcher" class="sr-only">Pilih Ruang Kerja Aktif</label>
		<select
			id="context-switcher"
			value={activeContext?.id ?? ""}
			onchange={handleChange}
			class="min-h-11 w-full max-w-xs min-w-0 cursor-pointer truncate rounded-md border border-slate-300 bg-white px-3 py-1.5 text-sm font-medium text-slate-800 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-teal-700"
		>
			{#each contexts as ctx (ctx.id)}
				<option value={ctx.id}>
					{ctx.workspace_name} ({roleLabels[ctx.role_code] ?? ctx.role_code})
				</option>
			{/each}
		</select>
	</div>
{/if}
