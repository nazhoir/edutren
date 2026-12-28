<script lang="ts">
import { controlClass } from "../../../../shared/ui/form/control";
import { Icon } from "../../../../shared/ui/index";
import type { Group } from "./timetable";

const {
	groups,
	value,
	onChange,
	note = () => "",
	label = "Kelas",
}: {
	groups: Pick<Group, "id" | "name">[];
	value: string;
	onChange: (id: string) => void;
	/** Short remark after the name, e.g. how many hours are left. */
	note?: (id: string) => string;
	label?: string;
} = $props();

const index = $derived(groups.findIndex((g) => g.id === value));
const step = (by: number) => {
	const next = groups[index + by];
	if (next) onChange(next.id);
};
const arrow =
	"grid size-11 shrink-0 cursor-pointer place-items-center rounded-md border border-slate-300 bg-white text-slate-700 hover:bg-slate-50 disabled:cursor-not-allowed disabled:text-slate-400";
</script>

<div class="flex w-full items-center gap-1 sm:w-auto">
	<button type="button" class={arrow} aria-label="{label} sebelumnya" disabled={index <= 0} onclick={() => step(-1)}><Icon name="chevron-left" size={17} /></button>
	<select
		class="{controlClass} min-w-0 flex-1 font-medium sm:w-60"
		aria-label={label}
		{value}
		onchange={(e) => {
			const next = e.currentTarget.value;
			// The owner may refuse the change, so show its value until it accepts.
			e.currentTarget.value = value;
			onChange(next);
		}}
	>
		{#each groups as g (g.id)}<option value={g.id}>{g.name}{note(g.id)}</option>{/each}
	</select>
	<button type="button" class={arrow} aria-label="{label} berikutnya" disabled={index < 0 || index >= groups.length - 1} onclick={() => step(1)}><Icon name="chevron-right" size={17} /></button>
</div>
