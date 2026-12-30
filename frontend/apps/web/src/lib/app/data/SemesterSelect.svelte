<script lang="ts">
// Which semester a list shows; hidden while the workspace has no semesters.
import { controlClass } from "../../shared/ui/form/control";
import { semesterLabel } from "./semester";
import { semesterChoice } from "./semesterChoice.svelte";
</script>

{#if semesterChoice.all.length}
	<label class="flex items-center gap-2 text-sm text-slate-600">
		Semester
		<select class="{controlClass} w-auto" bind:value={semesterChoice.id}>
			{#each semesterChoice.all as one (one.id)}
				<option value={one.id}>{semesterLabel(one)}{one.is_active ? " (aktif)" : ""}</option>
			{/each}
			<option value="">Semua semester</option>
		</select>
	</label>
{/if}
